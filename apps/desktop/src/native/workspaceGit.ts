import { type ProjectId, WS_METHODS } from "@t3tools/contracts";
import * as Effect from "effect/Effect";
import * as Schedule from "effect/Schedule";
import * as Stream from "effect/Stream";
import type { openEnvironmentRpc } from "./environmentRpc.ts";

type Rpc = Effect.Success<ReturnType<typeof openEnvironmentRpc>>;
export type GitTarget = { draft: boolean; target: string; cwd: string };

type Project = { id: ProjectId; tracks_folders?: boolean };
type Emit = (nonRepo: boolean, tracksGit: boolean) => void;

export function watchWorkspaceGit(
  signal: AbortSignal,
  session: { canWriteGit: boolean; vcsBranchStatus: boolean },
  currentProject: (target: GitTarget) => Project | undefined,
) {
  let rpc: Rpc | undefined;
  let selected: { id: number; target: GitTarget; emit: Emit } | undefined;
  let active: AbortController | undefined;
  let trackedProject: Project | undefined;
  let tracksGit = false;
  let nonRepo = false;
  let initializing = false;

  function stop() {
    active?.abort();
    active = undefined;
    if (nonRepo) selected?.emit(false, false);
    tracksGit = false;
    trackedProject = undefined;
    nonRepo = false;
    initializing = false;
  }

  function reconcile() {
    const project = selected && currentProject(selected.target);
    if (!rpc || !selected || !project) {
      stop();
      return;
    }
    const tracked = selected.target.draft && project.tracks_folders ? project : undefined;
    if (active && tracked === trackedProject) return;
    active?.abort();
    initializing = false;
    trackedProject = tracked;
    active = new AbortController();
    const lifetime = AbortSignal.any([signal, active.signal]);
    const { target, emit } = selected;
    const connected = rpc;
    const publish = (value: boolean, hasTrackedGit = false) => {
      if (!lifetime.aborted && (nonRepo !== value || tracksGit !== hasTrackedGit)) {
        nonRepo = value;
        tracksGit = hasTrackedGit;
        emit(value, hasTrackedGit);
      }
    };
    void Effect.runPromise(
      Stream.suspend(() =>
        session.vcsBranchStatus
          ? connected[WS_METHODS.subscribeVcsBranch]({ cwd: target.cwd })
          : connected[WS_METHODS.subscribeVcsStatus]({
              cwd: target.cwd,
              includeRemote: false,
            }).pipe(
              Stream.filter((event) => event._tag !== "remoteUpdated"),
              Stream.map(({ local }) => ({ refName: local.refName, isRepo: local.isRepo })),
            ),
      ).pipe(
        Stream.runForEach((status) =>
          Effect.gen(function* () {
            const isRepo =
              status.isRepo ??
              (status.refName !== null ||
                (yield* connected[WS_METHODS.vcsRefreshStatus]({
                  cwd: target.cwd,
                  localOnly: true,
                })).isRepo);
            const hasTrackedGit =
              !isRepo && tracked
                ? yield* connected[WS_METHODS.workspaceListFolders]({ projectId: tracked.id }).pipe(
                    Effect.map(({ folders }) => folders.some((folder) => folder.state === "git")),
                    Effect.orElseSucceed(() => true),
                  )
                : false;
            publish(!isRepo, hasTrackedGit);
          }),
        ),
        Effect.andThen(Effect.fail("Branch subscription ended")),
        Effect.ensuring(Effect.sync(() => publish(false))),
        Effect.retry(
          Schedule.min([Schedule.exponential("1 second"), Schedule.spaced("30 seconds")]),
        ),
      ),
      { signal: lifetime },
    ).catch(() => {});
  }

  return {
    reconcile,
    connect(next: Rpc | undefined) {
      stop();
      rpc = next;
      reconcile();
    },
    select(id: number, target: GitTarget | null, emit: Emit) {
      stop();
      selected = target ? { id, target, emit } : undefined;
      reconcile();
    },
    async initialize(id: number) {
      if (
        !rpc ||
        !active ||
        !selected ||
        selected.id !== id ||
        !session.canWriteGit ||
        !nonRepo ||
        initializing ||
        !currentProject(selected.target)
      )
        return false;
      const owner = active;
      initializing = true;
      try {
        await Effect.runPromise(rpc[WS_METHODS.vcsInit]({ cwd: selected.target.cwd }), {
          signal: AbortSignal.any([signal, owner.signal]),
        });
        if (active === owner && nonRepo) {
          nonRepo = false;
          tracksGit = false;
          selected?.emit(false, false);
        }
        return true;
      } finally {
        if (active === owner) initializing = false;
      }
    },
  };
}

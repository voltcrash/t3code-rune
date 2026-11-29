import type { ProjectId, ProjectScript, ServerSettings } from "@t3tools/contracts";
import { resolveProjectScripts } from "@t3tools/shared/projectScripts";

export {
  type ProjectScriptInput,
  buildProjectScript,
  commandForProjectScript,
  projectScriptIdFromCommand,
  releaseClaimedRoles,
  nextProjectScriptId,
  primaryProjectScript,
} from "@t3tools/shared/projectScripts";

/** Shortcuts are keyed by script id per environment, so new ids must avoid every project's. */
export function projectScriptIdsInEnvironment(
  settings: ServerSettings,
  environmentProjects: ReadonlyArray<{ id: ProjectId; scripts: readonly ProjectScript[] }>,
): string[] {
  return [
    ...settings.defaultProjectScripts,
    ...Object.values(settings.projectSettingsOverrides).flatMap(
      (entry) => entry.defaultProjectScripts ?? [],
    ),
    ...environmentProjects.flatMap((project) => resolveProjectScripts(settings, project)),
  ].map((script) => script.id);
}

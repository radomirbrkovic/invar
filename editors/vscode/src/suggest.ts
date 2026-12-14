// The test command the Initialize box is prefilled with, guessed from the
// project's files. It only fills the box: the developer edits or confirms it,
// and `invar init` is what accepts or refuses it. Kept apart from `vscode` and
// from the file system, so that each rule can be tested.

/** What the box shows when there is no suggestion: `invar init`'s own example. */
export const EXAMPLE = "vendor/bin/pest --colors=never --log-junit '{report}' '{files}'";

export interface ProjectFiles {
  /** Whether a file exists, relative to the folder, with `/`. */
  exists(file: string): boolean;
  /** A file's text, or undefined when it cannot be read. */
  read(file: string): string | undefined;
}

interface Rule {
  matches(files: ProjectFiles): boolean;
  command: string;
}

/** In this order; the first that matches wins. Jest is left out: jest-junit takes its report path only from the environment or a config file, never as an argument. */
const RULES: readonly Rule[] = [
  {
    matches: (f) => f.exists("vendor/bin/pest"),
    command: "vendor/bin/pest --colors=never --log-junit '{report}' '{files}'",
  },
  {
    matches: (f) => f.exists("vendor/bin/phpunit"),
    command: "vendor/bin/phpunit --colors=never --log-junit '{report}' '{files}'",
  },
  {
    matches: (f) => namesPytest(f.read("pyproject.toml")) || namesPytest(f.read("pytest.ini")),
    command: "pytest --junit-xml '{report}' '{files}'",
  },
  {
    matches: (f) => hasDevDependency(f.read("package.json"), "vitest"),
    command: "npx vitest run --reporter=junit --outputFile '{report}' '{files}'",
  },
];

/** The command for the box, or undefined when no rule matches. */
export function suggestCommand(files: ProjectFiles): string | undefined {
  return RULES.find((rule) => rule.matches(files))?.command;
}

function namesPytest(text: string | undefined): boolean {
  return text !== undefined && /pytest/.test(text);
}

function hasDevDependency(text: string | undefined, name: string): boolean {
  if (text === undefined) return false;
  let manifest: unknown;
  try {
    manifest = JSON.parse(text);
  } catch {
    return false;
  }
  if (typeof manifest !== "object" || manifest === null) return false;
  const dev = (manifest as Record<string, unknown>).devDependencies;
  return typeof dev === "object" && dev !== null && !Array.isArray(dev) && Object.hasOwn(dev, name);
}

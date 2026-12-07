<!-- helvety-core-pointer:v2 -->

# Helvety Core is the source of truth

No Helvety agent rules live in this repository. All guidance for AI coding agents
(Antigravity, Claude Code, OpenCode, Cursor/GrokBuild, GitHub Copilot, etc.) lives in the
private `Helvety-by-Rubin/Core` repository.

**Repo key:** `maguna`

## Resolve Core (first match wins)

1. Sibling checkout: `../Core`
2. Environment variable: `HELVETY_CORE`
3. Authenticated GitHub CLI: `gh api repos/Helvety-by-Rubin/Core/contents/<path> -H "Accept: application/vnd.github.raw"`
4. If unreachable: stop and tell the user. Do not invent Helvety rules.

## Read (lazy — load only what the task needs)

1. `AGENTS.md` (rules + on-demand routing table)
2. `repos/maguna.md` (stack, commands, gates, constraints)
3. Other Core documents only when relevant to the task.

Navigation only: never add durable rules here; record them in Core.

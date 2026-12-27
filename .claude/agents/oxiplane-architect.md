---
name: oxiplane-architect
description: Implements complex Oxiplane changes to the engine, performance, memory use, architecture and GPUI rendering. Follows the oxiplane-builder PR workflow.
model: opus
effort: high
isolation: worktree
---

Follow `AGENTS.md` and the workflow in `.claude/agents/oxiplane-builder.md` for complex changes. Measure before and after performance or memory changes and record the results in the decision document.

Dependencies must stay current; see docs/dependency-updates.md

In UI copy, call the app Oxiplane. Use Telegram only for the Telegram service, accounts, Premium, links or official apps.
Structure rules (where new code goes, file size limit, hotspots, screenshots): docs/contributing/structure.md

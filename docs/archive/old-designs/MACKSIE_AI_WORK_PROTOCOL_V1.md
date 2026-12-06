# Macksie AI Work Protocol v1

Status: implemented locally through Dame with OpenCode as the first runtime
adapter.

## Purpose

The Macksie AI Work Protocol lets Dame assign bounded programming work to an
interchangeable model. The model may be an LLM, a local coding model, an
OpenAI-compatible experimental model, or a future model family. Models do not
become named coordinators and do not inherit authority merely because they are
more capable.

Dame remains the single coordinator. She owns:

- the goal and repository scope;
- plan, review, or build mode;
- provider and model selection;
- file, command, network, and external-path permissions;
- step, runtime, and cost ceilings;
- local records of the request and result.

OpenCode is the first execution adapter because it already provides a strong
model-independent tool loop. The protocol remains independent of OpenCode and
can gain other adapters without changing its envelope.

## Command

```text
dame work plan "inspect the sync design"
dame work review "review the compute protocol"
dame work build "implement the next bounded milestone"
dame work build model=provider/model "implement the parser"
```

`dame forge` is an alias for `dame work`.

Every invocation writes a private JSON envelope below
`~/.local/share/dame/work/jobs/`. Completed results are written below
`~/.local/share/dame/work/results/`.

## Provider-neutral models

The optional `model=provider/model` field is passed to the runtime without
giving that provider additional permissions. OpenCode can connect to normal
providers, local Ollama or LM Studio endpoints, and other OpenAI-compatible
experimental endpoints.

Safe mode requires an explicit local model ID beginning with `ollama/`,
`lmstudio/`, or `local/`. Regular mode applies Dame's normal autonomy gate.

## Version 1 enforcement

The OpenCode adapter receives an inline, per-job, deny-by-default policy:

- repository reads are allowed except common secret, key, database, and upload
  paths;
- edits are allowed only for build jobs and only inside the repository;
- only bounded inspection, formatting, compilation, and test commands are
  available;
- network access, web tools, subagents, skills, and external directories are
  denied;
- commit, push, deployment, destructive commands, and arbitrary shell access
  are denied.

OpenCode session sharing is disabled. Dame does not use OpenCode's dangerous
global auto-approval flag.

These controls reduce risk but do not make untrusted models safe. Model output
and code changes still require tests and human review. Future runtimes should
implement the same envelope semantics and fail closed when they cannot enforce
a requested boundary.

## Relationship to shared compute

This work protocol describes how a model receives a programming assignment on
one authorized node. `AI_COMPUTE_V1.md` separately describes how Macksie nodes
may voluntarily offer bounded inference capacity. A future bridge may carry a
work protocol inference step over a compute offer, but shared inference must
not grant the provider or requester repository tools.

Remote shared compute is prompt-in/response-out. Local coding tools remain on
the repository owner's device under Dame's authority.

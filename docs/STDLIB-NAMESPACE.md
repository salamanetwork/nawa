# Official standard library namespace (integration proposal)

The reserved prefix is `Nawa.` (case-sensitive), consistent with existing
`Nawa.IO`, `Nawa.Math`, and other standard modules. User/project packages must
use their own names. A local Nawa/Statistics.nw must not override a trusted
standard module. Imports name the module; the class is used without the prefix,
just as Math.sqrt is used after import Nawa.Math.

New optional pure NAWA modules: `Nawa.Statistics` and `Nawa.LinearAlgebra`.
Both depend on Nawa.Math; the new frontend includes it when required.
No new native declarations are needed, and Stage 0 remains a bootstrap
compiler; it rejects these front-end-only imports with a clear diagnostic.
The files are also included by `nawa setup` and by the distribution's library
copy. REPL explicit imports are supported; its original implicit imports
are not expanded to every new library.

Source of truth for ongoing development: https://github.com/salamanetwork/nawa-stdlib
(snapshot f248425e7c36bd301d79cb4c028a6715e8c81ce7). The copies in lib/Nawa are reviewed
distribution snapshots, not a second independent implementation. Future
promotion should update source files, the stable module catalog, dependencies
and tests together. Old module IDs are unchanged. No filesystem-wide fallback
for unknown Nawa.* names; the trusted catalog protects against accidental
namespace impersonation. A future NDL-driven catalog should preserve these
properties, including deterministic IDs and trusted distribution roots.

//! Property tests of the bugs fixed in `core`, each stated for every input
//! of its shape instead of the one example that found it: the release that
//! fixed it is named above each.

/// How the shell reader reads quotes, comments and text.
mod shell;

/// How the gate judges, and how it builds mutants into schemata.
mod gate;

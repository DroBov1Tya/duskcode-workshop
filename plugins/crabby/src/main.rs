//! Crabby: a desktop interface for Dusk Code, as a plugin. This program opens and owns
//! the window, serves the page (`ui/`, built by `build.rs`) and carries its requests to
//! the core; all of that is `interface_kit`, shared with the Workshop's other interfaces.

interface_kit::main!("crabby", "Crabby");

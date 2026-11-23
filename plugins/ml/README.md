# Model runners

One program per model family (lucem's `lucem-ml-sam`, `-stardist`, `-instanseg`), run by the app
and the command line as a process: ONNX Runtime and the models' own licences stay out of garnish
itself. Each program's weights come from `garnish-hub` (verified downloads). Add the crate to the
workspace and to a layer (or `[rules] isolated`) in kitchen.toml.

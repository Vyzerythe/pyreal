# wgpu-hal 30.0.1, patched for Pyreal

This is wgpu-hal 30.0.1 from crates.io (MIT or Apache-2.0, `LICENSE.MIT` and `LICENSE.APACHE`),
patched in through `[patch.crates-io]` in the workspace's `Cargo.toml`. The first commit that
added it holds the crate as published. The changes since are Pyreal's.

## The change

On Direct3D 12, wgpu-hal writes each shader as HLSL and compiles it to DXIL with DXC every time
a pipeline is made. It keeps the result only in memory for that run, and wgpu has no pipeline
cache for Direct3D 12. On the Surface (Intel Arc 140V) that made a warm start spend 17 s making
pipelines, against 6 s on Vulkan with its pipeline cache.

The patch keeps the DXIL in files:

- `src/dx12/disk_cache.rs` (new): one file per compiled shader in the folder `set_dir` names,
  under a subfolder for this crate's version. Each file is named by a 128-bit hash of what the
  compile reads: this crate's version, the compiler, the HLSL, its entry point, the target and the
  flags. A mark, the key, the length and a checksum wrap the bytes. A file that doesn't match is
  compiled again, and nothing here can fail a pipeline.
- `src/dx12/device.rs`, in `load_shader`: before DXC runs, the file for the key is read and its
  DXIL used. After DXC runs, its output is written. FXC's output is never kept.
- `src/dx12/mod.rs`: `pub mod disk_cache`.

Pyreal sets the folder to `Cache\dxil` in its settings folder (`pyreal-engine`'s
`pipeline_cache::set_dir`) and logs how many shaders were read and how many compiled.

## Updating wgpu

When wgpu moves to a new wgpu-hal, copy the new version from crates.io over this folder in a
commit of its own. Apply the three changes above again, then update this file and the version
in the workspace's `[patch.crates-io]` comment. If upstream wgpu-hal gains a Direct3D 12 shader
or pipeline cache of its own, remove the patch and this folder.

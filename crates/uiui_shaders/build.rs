//! Translates the WGSL programs to HLSL with naga and compiles them with `fxc.exe`.

use naga::back::{PipelineConstants, hlsl};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::{AddressSpace, ImageClass, ShaderStage, StorageAccess, TypeInner};
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Module {
    files: &'static [&'static str],
    entries: &'static [Entry],
}

struct Entry {
    /// The Rust constant the program is published as.
    name: &'static str,
    entry: &'static str,
    variants: Variants,
}

enum Variants {
    One,
    /// The glass background's switches, one bit each: effects 1, refraction 2, controls 4.
    Glass,
}

const fn one(name: &'static str, entry: &'static str) -> Entry {
    Entry { name, entry, variants: Variants::One }
}

const fn glass(name: &'static str, entry: &'static str) -> Entry {
    Entry { name, entry, variants: Variants::Glass }
}

const MODULES: &[Module] = &[
    Module {
        files: &["Window", "Clip", "Shape"],
        entries: &[one("SHAPE_VS", "shape_vertex"), one("SHAPE_PS", "shape_fragment")],
    },
    Module {
        files: &["Window", "Clip", "SurfaceTypes", "Surface"],
        entries: &[
            one("SURFACE_VS", "surface_vertex"),
            one("SURFACE_PS", "surface_fragment"),
            one("BACKDROP_MATRIX_PS", "backdrop_matrix_fragment"),
            one("DOWNSAMPLE_PS", "downsample_fragment"),
            one("FIELD_BLUR_PS", "field_blur_fragment"),
            one("FIELD_RESOLVE_PS", "field_resolve_fragment"),
        ],
    },
    Module {
        files: &["Window", "Clip", "SurfaceTypes", "ipr/SDFElement", "ipr/SDFEffect", "Highlight"],
        entries: &[one("HIGHLIGHT_PS", "highlight_fragment"), one("LIGHT_PS", "light_fragment")],
    },
    Module {
        files: &["Window", "Clip", "ipr/Sampling", "ipr/SDFElement", "ipr/Glass"],
        entries: &[
            glass("GLASS_BACKGROUND_FIELD_PS", "glassBackgroundFragment"),
            glass("GLASS_BACKGROUND_ELEMENT_PS", "glassBackgroundSDFFragment"),
            one("GLASS_FOREGROUND_FIELD_PS", "glassForegroundFragment"),
            one("GLASS_FOREGROUND_ELEMENT_PS", "glassForegroundSDFFragment"),
        ],
    },
    Module { files: &["Window", "ipr/SDFElement", "Field"], entries: &[one("FIELD_PS", "field_fragment")] },
    Module {
        files: &["Window", "ipr/SDFElement", "ipr/SDFEffect", "ipr/SDFField"],
        entries: &[one("DISPLACEMENT_PS", "sdfGlassDisplacementFragment")],
    },
    Module {
        files: &["Window", "ipr/Sampling", "ipr/VariableBlur"],
        entries: &[
            one("CHAIN_MIRROR_CS", "variableBlurMirrorCopyKernel"),
            one("CHAIN_DOWNSAMPLE_CS", "variableBlurDownsampleKernel"),
            one("CHAIN_BLUR_PS", "variableBlurFragment"),
        ],
    },
    Module {
        files: &["Window", "ipr/Sampling", "ipr/AnalyticImage", "ipr/ColorOperation", "ipr/Filters"],
        entries: &[
            one("COLOR_MATRIX_PS", "colorMatrixFragment"),
            one("OPACITY_PAIR_PS", "opacityPairFragment"),
            one("DISPLACEMENT_MAP_PS", "displacementMapFragment"),
            one("LUMINANCE_CURVE_PS", "luminanceCurveMapFragment"),
        ],
    },
];

/// What this port changes in IPR's own files: file, text, replacement, how often it occurs.
const PATCHES: &[(&str, &str, &str, usize)] = &[
    // Glass fades and is clipped by the layers above it, like everything else.
    (
        "ipr/Glass",
        "    outerParts: i32,\n    edrScale: f32,\n}",
        "    outerParts: i32,\n    edrScale: f32,\n    opacity: f32,\n    firstClip: u32,\n    clipCount: u32,\n}\n\n\
         fn glassVisibility(p: vec2f) -> f32 {\n    \
         return glassDraw.opacity * clip_coverage(p, glassDraw.firstClip, glassDraw.clipCount);\n}",
        1,
    ),
    ("ipr/Glass", "return shadeGlassBackground(surface);", "return shadeGlassBackground(surface) * visibility;", 2),
    ("ipr/Glass", "glassDraw.edrScale);\n}", "glassDraw.edrScale) * visibility;\n}", 2),
    // IPR's targets start at the window's corner, this port's anywhere.
    (
        "ipr/Glass",
        "let p = position.xy;",
        "let p = window_pixel(position);\n    let visibility = glassVisibility(p);",
        4,
    ),
    ("ipr/SDFField", " position.xy", " window_pixel(position)", 4),
    ("ipr/VariableBlur", " position.xy", " window_pixel(position)", 1),
    ("ipr/Filters", " position.xy", " window_pixel(position)", 8),
];

struct Job {
    name: String,
    stage: ShaderStage,
    entry: String,
    source: PathBuf,
    object: PathBuf,
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=wgsl");
    println!("cargo:rerun-if-env-changed=GPUI_FXC_PATH");

    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("wgsl");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");

    let mut table = String::new();
    let mut jobs = Vec::new();
    for module in MODULES {
        translate(module, &root, &out, &mut jobs, &mut table);
    }
    if windows && cfg!(windows) {
        compile(&jobs);
    } else {
        for job in &jobs {
            fs::write(&job.object, []).unwrap();
        }
    }
    fs::write(out.join("programs.rs"), table).unwrap();
}

fn translate(module: &Module, root: &Path, out: &Path, jobs: &mut Vec<Job>, table: &mut String) {
    let mut code = "diagnostic(off, derivative_uniformity);\n".to_string();
    for file in module.files {
        let path = root.join(format!("{file}.wgsl"));
        let mut text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (_, old, new, count) in PATCHES.iter().filter(|patch| patch.0 == *file) {
            assert_eq!(text.matches(old).count(), *count, "{file} no longer has {old:?} as often");
            text = text.replace(old, new);
        }
        code.push_str(&text);
    }
    let code = code.replace("CHAIN_FORMAT", "rgba8unorm");
    let label = module.files.join(" + ");
    let parsed = naga::front::wgsl::parse_str(&code).unwrap_or_else(|e| panic!("{label}: {}", e.emit_to_string(&code)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&parsed)
        .unwrap_or_else(|e| panic!("{label}: {}", e.emit_to_string(&code)));

    for entry in module.entries {
        let point = parsed
            .entry_points
            .iter()
            .find(|point| point.name == entry.entry)
            .unwrap_or_else(|| panic!("{label} has no entry point {}", entry.entry));
        let variants: Vec<(String, PipelineConstants)> = match entry.variants {
            Variants::One => vec![(entry.name.to_string(), PipelineConstants::default())],
            Variants::Glass => (0..8u32)
                .map(|bits| {
                    let constants = [("enableEffects", 1), ("enableRefraction", 2), ("enableControls", 4)]
                        .into_iter()
                        .map(|(name, bit)| (name.to_string(), f64::from(u32::from(bits & bit != 0))))
                        .collect();
                    (format!("{}_{bits}", entry.name), constants)
                })
                .collect(),
        };
        for (name, constants) in &variants {
            let (text, function) = to_hlsl(&parsed, &info, point.stage, entry.entry, constants, name);
            let source = out.join(format!("{name}.hlsl"));
            fs::write(&source, text).unwrap();
            jobs.push(Job {
                name: name.clone(),
                stage: point.stage,
                entry: function,
                source,
                object: out.join(format!("{name}.cso")),
            });
        }
        let stage = match point.stage {
            ShaderStage::Vertex => "Vertex",
            ShaderStage::Fragment => "Pixel",
            _ => "Compute",
        };
        let programs: Vec<String> = variants
            .iter()
            .map(|(name, _)| {
                format!(
                    "Program {{ name: \"{name}\", stage: Stage::{stage}, dxbc: include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}.cso\")) }}"
                )
            })
            .collect();
        match entry.variants {
            Variants::One => writeln!(table, "pub static {}: Program = {};", entry.name, programs[0]),
            Variants::Glass => writeln!(table, "pub static {}: [Program; 8] = [{}];", entry.name, programs.join(", ")),
        }
        .unwrap();
    }
}

fn to_hlsl(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    stage: ShaderStage,
    entry: &str,
    constants: &PipelineConstants,
    name: &str,
) -> (String, String) {
    let (module, info) =
        naga::back::pipeline_constants::process_overrides(module, info, Some((stage, entry)), constants)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let target = |register| hlsl::BindTarget {
        space: 0,
        register,
        binding_array_size: None,
        dynamic_storage_buffer_offsets_index: None,
        restrict_indexing: false,
    };
    let mut binding_map = hlsl::BindingMap::default();
    let mut taken = Vec::new();
    for (_, global) in module.global_variables.iter() {
        let Some(binding) = global.binding else { continue };
        let class = match global.space {
            AddressSpace::Storage { access } if access.contains(StorageAccess::STORE) => 'u',
            AddressSpace::Storage { .. } => 't',
            AddressSpace::Handle => match module.types[global.ty].inner {
                TypeInner::Sampler { .. } => 's',
                TypeInner::Image { class: ImageClass::Storage { .. }, .. } => 'u',
                _ => 't',
            },
            _ => panic!("{name}: uniform buffers are not used"),
        };
        assert!(!taken.contains(&(class, binding.binding)), "{name}: two resources at {class}{}", binding.binding);
        taken.push((class, binding.binding));
        binding_map.insert(binding, target(binding.binding));
    }
    let options = hlsl::Options {
        shader_model: hlsl::ShaderModel::V5_0,
        binding_map,
        fake_missing_bindings: false,
        special_constants_binding: Some(target(0)),
        sampler_buffer_binding_map: (0..4)
            .map(|group| (hlsl::SamplerIndexBufferKey { group }, target(100 + group)))
            .collect(),
        zero_initialize_workgroup_memory: false,
        restrict_indexing: false,
        force_loop_bounding: false,
        ..Default::default()
    };
    let pipeline = hlsl::PipelineOptions { entry_point: Some((stage, entry.to_string())), ..Default::default() };
    let mut text = String::new();
    let reflection = hlsl::Writer::new(&mut text, &options, &pipeline)
        .write(&module, &info, None)
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let function = reflection.entry_point_names.into_iter().find_map(Result::ok).unwrap_or_else(|| entry.to_string());
    (to_shader_model_5(&text), function)
}

/// naga writes samplers as an index into a bindless heap and constants as `ConstantBuffer<T>`, which
/// both need shader model 5.1. Direct3D 11 stops at 5.0, so they become plain registers.
fn to_shader_model_5(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("SamplerState nagaSamplerHeap[")
            || trimmed.starts_with("SamplerComparisonState nagaComparisonSamplerHeap[")
            || (trimmed.starts_with("StructuredBuffer<uint> nagaGroup") && trimmed.contains("SamplerIndexArray"))
        {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("static const SamplerState ")
            && let Some((name, _)) = rest.split_once(" = ")
            && let Some(open) = rest.rfind('[')
        {
            let register: String = rest[open + 1..].chars().take_while(char::is_ascii_digit).collect();
            writeln!(out, "SamplerState {name} : register(s{register});").unwrap();
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("ConstantBuffer<NagaConstants> _NagaConstants: ") {
            let register = rest.trim_end_matches(';');
            writeln!(out, "cbuffer NagaConstantsBlock : {register} {{ NagaConstants _NagaConstants; }}").unwrap();
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn compile(jobs: &[Job]) {
    let fxc = find_fxc();
    let next = AtomicUsize::new(0);
    let errors = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let profile = match job.stage {
                        ShaderStage::Vertex => "vs_5_0",
                        ShaderStage::Fragment => "ps_5_0",
                        _ => "cs_5_0",
                    };
                    let output = Command::new(&fxc)
                        .args(["/nologo", "/O3", "/T", profile, "/E", &job.entry, "/Fo"])
                        .arg(&job.object)
                        .arg(&job.source)
                        .output()
                        .unwrap_or_else(|e| panic!("{}: {e}", fxc.display()));
                    if !output.status.success() {
                        let text = String::from_utf8_lossy(&output.stderr);
                        let lines: Vec<_> = text.lines().filter(|line| line.contains("error")).take(6).collect();
                        errors.lock().unwrap().push(format!("{}: {}", job.name, lines.join(" | ")));
                    }
                }
            });
        }
    });
    let errors = errors.into_inner().unwrap();
    assert!(errors.is_empty(), "fxc failed:\n{}", errors.join("\n"));
}

fn find_fxc() -> PathBuf {
    if let Some(path) = env::var_os("GPUI_FXC_PATH").map(PathBuf::from).filter(|path| path.is_file()) {
        return path;
    }
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    find_msvc_tools::find_windows_sdk(&arch)
        .and_then(|sdk| sdk.path().map(|directory| directory.join("fxc.exe")).find(|path| path.is_file()))
        .expect("fxc.exe was not found. Install the Windows SDK or set GPUI_FXC_PATH.")
}

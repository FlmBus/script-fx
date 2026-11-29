//! What a big moving blur costs per frame: the same three drifting blobs over the whole surface,
//! blurred (a) with SVG.blur (feGaussianBlur at full resolution), (b) as a `soft` component
//! (rasterised small, Kawase, stretched by the GPU). 120 animated frames per run.
//! cargo run --release -p ui-components --example blur_bench
use std::time::Instant;

use ui_components::{Inputs, Ui};

const BLOBS: &str = r##"
local function blobs(p, filter)
  local t = p.time or 0
  local out = {}
  for k = 1, 3 do
    out[#out + 1] = SVG.circle { cx = 420 + math.cos(t + k) * 200, cy = 280 + math.sin(t * 1.3 + k) * 120,
                                 r = 160, fill = ({ "#ff3d7f", "#3dd6ff", "#ff9f43" })[k], opacity = 0.5, filter = filter }
  end
  return out
end
"##;

fn patch(dir: &std::path::Path, soft: bool, radius: f32) {
    std::fs::create_dir_all(dir.join("ui")).unwrap();
    std::fs::write(dir.join("init.luau"), "local ui = require(\"@self/ui\")\nreturn Patch.new(\"Bench\", { surface = ui.Surface.new({}) })\n").unwrap();
    let body = if soft {
        format!("{BLOBS}\nlocal Blur = Component.define {{ name = \"Blur\", animated = true, soft = {radius}, render = function(p) return blobs(p, nil) end }}")
    } else {
        format!("{BLOBS}\nlocal Blur = Component.define {{ name = \"Blur\", animated = true, render = function(p)\n  local id, defs = SVG.blur({radius}, 1)\n  local out = blobs(p, string.format(\"url(#%s)\", id))\n  table.insert(out, 1, defs)\n  return out\nend }}")
    };
    std::fs::write(dir.join("ui/init.luau"), format!("{body}\nlocal Surface = Component.define {{ name = \"Surface\", render = function(p) return {{ Blur.new {{}} }} end }}\nreturn {{ Surface = Surface }}\n")).unwrap();
}

fn main() {
    let root = std::env::temp_dir().join(format!("scriptfx-blur-bench-{}", std::process::id()));
    println!("{:<34} {:>6} {:>10} {:>10} {:>12}", "blur", "scale", "ms/frame", "max ms", "upload kB");
    for radius in [20.0, 60.0] {
        for (name, soft) in [("SVG.blur (Gaussian, full res)", false), ("soft (small + Kawase)", true)] {
            for scale in [1.0, 2.0] {
                let dir = root.join(format!("{soft}-{radius}"));
                patch(&dir, soft, radius);
                let mut ui = Ui::load(&dir).unwrap_or_else(|e| panic!("{e}"));
                let (bound, meter, series) = (|_: &str| None, |_: &str| None, |_: &str| None);
                let (mut total, mut max, mut bytes) = (0.0f32, 0.0f32, 0usize);
                for i in 0..120 {
                    let inputs = Inputs { time: i as f32 / 60.0, hover: None, active: None, bound: &bound, meter: &meter, series: &series };
                    let t = Instant::now();
                    ui.update(&inputs, scale);
                    let ms = t.elapsed().as_secs_f32() * 1000.0;
                    total += ms;
                    max = max.max(ms);
                    bytes += ui.layers().iter().filter(|l| l.changed).filter_map(|l| l.pixmap).map(|p| p.data().len()).sum::<usize>();
                }
                assert!(ui.errors().is_empty(), "{:?}", ui.errors());
                println!("{:<34} {:>6} {:>10.2} {:>10.2} {:>12}", format!("{name}, r {radius}"), scale, total / 120.0, max, bytes / 120 / 1024);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

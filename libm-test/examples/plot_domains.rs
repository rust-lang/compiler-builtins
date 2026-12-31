//! Program to plot generator points for easy review. Saves to `target/plots`.
//!
//! Requires the `gnuplot` CLI utility to be installed.
//!
//! Note that running in release mode by default generates a _lot_ more datapoints, which
//! causes plotting to be extremely slow (some simplification to be done in the script).

use std::f32::consts::{LN_10, PI};
use std::path::Path;
use std::{env, f32, fs};

use gnuplot::AlignType::{AlignBottom, AlignRight};
use gnuplot::AutoOption::{Auto, Fix};
use gnuplot::Coordinate::Graph;
use gnuplot::LegendOption::Placement;
use gnuplot::PlotOption::{LineWidth, PointSymbol};
use gnuplot::TickOption::Format;
use gnuplot::{AxesCommon, Caption, Color, Figure};
use libm_test::generate::random::RandomInput;
use libm_test::generate::spaced::SpacedInput;
use libm_test::generate::{edge_cases, random, spaced};
use libm_test::{BaseName, CheckBasis, CheckCtx, GeneratorKind, MathOp, op};
use ndarray::linspace;

fn main() {
    let manifest_env = env::var("CARGO_MANIFEST_DIR").unwrap();
    let manifest_dir = Path::new(&manifest_env);
    let out_dir = manifest_dir.join("../target/plots");
    if !out_dir.exists() {
        println!("creating directory {out_dir:?}");
        fs::create_dir(&out_dir).unwrap();
    }

    let mut fg = Figure::new();

    // Plot a few domains with some functions that use them.
    plot_one_operator::<op::sqrtf::Routine>(&out_dir, &mut fg);
    plot_one_operator::<op::cosf::Routine>(&out_dir, &mut fg);
    plot_one_operator::<op::cbrtf::Routine>(&out_dir, &mut fg);
}

/// Run multiple generators for a single operator.
fn plot_one_operator<Op>(out_dir: &Path, fg: &mut Figure)
where
    Op: MathOp<RustArgs = (f32,)>,
    Op::RustArgs: SpacedInput<Op>,
    Op::RustArgs: RandomInput,
{
    let mut ctx = CheckCtx::new(Op::IDENTIFIER, CheckBasis::Mpfr, GeneratorKind::Spaced);
    let mut px = PlotCtx::default();
    match ctx.base_name {
        BaseName::Cos => {
            px.func = Some(f32::cos);
            px.xlims = (-6.0, 6.0);
            px.xlims_log = (-PI * 10.0, PI * 10.0);
        }
        BaseName::Cbrt => {
            px.func = Some(f32::cbrt);
            px.xlims = (-2.0, 2.0);
            px.xlims_log = (-1000.0, 1000.0);
        }
        BaseName::Sqrt => {
            px.func = Some(f32::sqrt);
            px.xlims = (-1.1, 6.0);
            px.xlims_log = (-1.1, 5000.0);
        }
        _ => unimplemented!("{}", ctx.base_name),
    };

    px.new_inputs(spaced::get_test_cases::<Op>(&ctx).0.map(|(x,)| x));
    plot_one_generator(out_dir, &ctx, fg, &mut px);

    ctx.gen_kind = GeneratorKind::Random;
    px.new_inputs(random::get_test_cases::<Op::RustArgs>(&ctx).0.map(|(x,)| x));
    plot_one_generator(out_dir, &ctx, fg, &mut px);

    // Edge cases don't do much beyond +/-1, except for infinity.
    match ctx.base_name {
        BaseName::Cos | BaseName::Cbrt => {
            px.xlims = (-1.1, 1.1);
            px.xlims_log = (-1.1, 1.1);
        }
        BaseName::Sqrt => {
            px.xlims = (-0.1, 1.1);
            px.xlims_log = (-0.1, 1.1);
        }
        _ => unimplemented!("{}", ctx.base_name),
    };
    ctx.gen_kind = GeneratorKind::EdgeCases;
    px.new_inputs(edge_cases::get_test_cases::<Op>(&ctx).0.map(|(x,)| x));
    plot_one_generator(out_dir, &ctx, fg, &mut px);
}

/// Context with reusable allocations.
#[derive(Default)]
struct PlotCtx {
    // Generator output and corresponding `y`.
    gen_x: Vec<f32>,
    gen_y: Vec<f32>,
    // Continuous function's points.
    func_x: Vec<f32>,
    func_y: Vec<f32>,

    // Optional only for default
    func: Option<fn(f32) -> f32>,
    xlims: (f32, f32),
    xlims_log: (f32, f32),
}

impl PlotCtx {
    fn new_inputs(&mut self, it: impl Iterator<Item = f32>) {
        self.gen_x.clear();
        self.gen_y.clear();
        let lim_min = self.xlims.0.min(self.xlims_log.0) - 1.0;
        let lim_max = self.xlims.1.max(self.xlims_log.1) + 1.0;
        let func = self.func.unwrap();
        for x in it {
            if x < lim_min || x > lim_max {
                continue;
            }

            let y = func(x);
            self.gen_x.push(x);
            self.gen_y.push(y);
        }
    }
}

/// Plot the output of a single generator.
fn plot_one_generator(out_dir: &Path, ctx: &CheckCtx, fg: &mut Figure, px: &mut PlotCtx) {
    let fn_name = ctx.base_name_str;
    let gen_name = ctx.gen_kind.as_str();
    let lin_out_file = out_dir.join(format!("plot-{fn_name}-{gen_name}.png"));
    let log_out_file = out_dir.join(format!("plot-{fn_name}-{gen_name}-log.png"));
    let steps = 1000;

    println!("{} inputs for {fn_name}-{gen_name}", px.gen_x.len());

    // Fill `x` with the iterator and `y` with `func(x)`
    let fill_func = |px: &mut PlotCtx, it: &mut dyn Iterator<Item = f32>| {
        let func = px.func.unwrap();
        px.func_x.clear();
        px.func_y.clear();
        px.func_x.extend(it);
        // Ensure 0 exists since otherwise some charts look incomplete.
        if let Err(idx) = px.func_x.binary_search_by(|x| x.total_cmp(&0.0)) {
            px.func_x.insert(idx, 0.0);
        }
        px.func_y.extend(px.func_x.iter().copied().map(|x| func(x)))
    };

    let lims = |(min, max): (f32, f32)| {
        let extra = (max - min) * 0.05;
        (min - extra, max + extra)
    };

    // Compute a bit beyond the limits so the chart goes past the edge
    let input_lims = lims(px.xlims);
    let input_lims_log = lims(px.xlims_log);

    let mut x = linspace(input_lims.0, input_lims.1, steps);
    fill_func(px, &mut x);
    plot_one(
        fg,
        px,
        &lin_out_file,
        &format!("{fn_name} {gen_name} (linear scale)"),
        false,
    );

    // Repeat with a pseudolog scale
    let mut x = pseudologspace(input_lims_log.0, input_lims_log.1, steps);
    fill_func(px, &mut x);
    plot_one(
        fg,
        px,
        &log_out_file,
        &format!("{fn_name} {gen_name} (log scale)"),
        true,
    );
}

fn plot_one(fg: &mut Figure, px: &mut PlotCtx, fpath: &Path, title: &str, logscale: bool) {
    fg.clear_axes();

    // Increase resolution
    let scale = 4;
    let mut pre_commands =
        format!("set terminal pngcairo fontscale {scale} linewidth {scale} pointscale {scale}\n");
    let markersize = if px.gen_x.len() < 10_000 { 6.0 } else { 4.0 };

    let ax = fg.axes2d();
    ax.lines(
        &px.func_x,
        &px.func_y,
        &[
            Caption("true function"),
            LineWidth(6.0),
            // Color `light-blue` with 60% alpha
            Color("#9aadd8e6".into()),
        ],
    );
    ax.points(
        &px.gen_x,
        &px.gen_y,
        &[
            Caption("checked inputs"),
            LineWidth(markersize),
            // Color `dark-blue` with 90% alpha
            Color("#e500008b".into()),
            PointSymbol('O'),
        ],
    );
    // Set to bottom right
    ax.set_legend(
        Graph(0.95),
        Graph(0.05),
        &[Placement(AlignRight, AlignBottom)],
        &[],
    );
    ax.set_x_grid(true);
    ax.set_y_grid(true);
    if logscale {
        ax.set_x_range(Fix(px.xlims_log.0.into()), Fix(px.xlims_log.1.into()));
        // Show as 10^x
        ax.set_x_ticks(Some((Auto, 0)), &[Format("10^{%T}")], &[]);
        // Trick to show a pseudolog10 x scale (log10 that works fine for negative inputs)
        pre_commands +=
            "set nonlinear x via asinh(x/2.0)/log(10.0) inverse 2.0*sinh(x*log(10.0))\n";
    } else {
        ax.set_x_range(Fix(px.xlims.0.into()), Fix(px.xlims.1.into()));
    }
    fg.set_title(&escape_latex(title));
    fg.set_pre_commands(&pre_commands);
    fg.save_to_png(fpath, 600 * scale, 450 * scale).unwrap();
}

/// `log10`-esque function that works for zero and negative numbers.
fn pseudolog10(x: f32) -> f32 {
    (x / 2.0).asinh() / LN_10
}

/// Inverse of [`pseudolog10`].
fn pseudopow10(x: f32) -> f32 {
    2.0 * (x * LN_10).sinh()
}

/// Spaced inputs within the pseudolog10 scale.
fn pseudologspace(start: f32, end: f32, steps: usize) -> impl Iterator<Item = f32> {
    linspace(pseudolog10(start), pseudolog10(end), steps).map(pseudopow10)
}

/// Avoid our titles turning into tex.
fn escape_latex(s: &str) -> String {
    s.replace("_", r"\_")
}

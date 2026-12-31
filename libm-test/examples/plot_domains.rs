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
use libm_test::generate::spaced::SpacedInput;
use libm_test::generate::{edge_cases, spaced};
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
{
    let mut ctx = CheckCtx::new(Op::IDENTIFIER, CheckBasis::Mpfr, GeneratorKind::Spaced);
    let mut inputs: Vec<f32> = Vec::new();
    let mut points = Points::default();

    inputs.clear();
    inputs.extend(spaced::get_test_cases::<Op>(&ctx).0.map(|(x,)| x));
    plot_one_generator(out_dir, &ctx, fg, &inputs, &mut points);

    ctx.gen_kind = GeneratorKind::EdgeCases;
    inputs.clear();
    inputs.extend(edge_cases::get_test_cases::<Op>(&ctx).0.map(|(x,)| x));
    plot_one_generator(out_dir, &ctx, fg, &inputs, &mut points);
}

/// Cache for computed plot points.
#[derive(Default)]
struct Points {
    /// Generator's points.
    gen_x: Vec<f32>,
    gen_y: Vec<f32>,
    /// Continuous function's points.
    func_x: Vec<f32>,
    func_y: Vec<f32>,
}

impl Points {
    fn clear(&mut self) {
        let Points {
            gen_x,
            gen_y,
            func_x,
            func_y,
        } = self;

        gen_x.clear();
        gen_y.clear();
        func_x.clear();
        func_y.clear();
    }
}

/// Plot the output of a single generator.
fn plot_one_generator(
    out_dir: &Path,
    ctx: &CheckCtx,
    fg: &mut Figure,
    inputs: &[f32],
    p: &mut Points,
) {
    let fn_name = ctx.base_name_str;
    let gen_name = ctx.gen_kind.as_str();
    println!("{} inputs for {fn_name}-{gen_name}", p.gen_x.len());
    let lin_out_file = out_dir.join(format!("plot-{fn_name}-{gen_name}.png"));
    let log_out_file = out_dir.join(format!("plot-{fn_name}-{gen_name}-log.png"));

    let func: fn(f32) -> f32;
    let mut xlims;
    let mut xlims_log;
    match ctx.base_name {
        BaseName::Cos => {
            func = f32::cos;
            xlims = (-6.0, 6.0);
            xlims_log = (-PI * 10.0, PI * 10.0);
        }
        BaseName::Cbrt => {
            func = f32::cbrt;
            xlims = (-2.0, 2.0);
            xlims_log = (-1000.0, 1000.0);
        }
        BaseName::Sqrt => {
            func = f32::sqrt;
            xlims = (-1.1, 6.0);
            xlims_log = (-1.1, 5000.0);
        }
        _ => unimplemented!("{}", ctx.base_name),
    };

    // Fill `y` with `func(x)`
    let fill_y =
        |xv: &mut Vec<f32>, yv: &mut Vec<f32>| yv.extend(xv.iter().copied().map(|x| func(x)));

    // Edge cases don't do much beyond +/-1, except for infinity.
    if ctx.gen_kind == GeneratorKind::EdgeCases {
        xlims = (-1.1, 1.1);
        xlims_log = (-1.1, 1.1);
    }

    let steps = 1000;

    p.clear();
    let input_lims = (xlims.0 - 1.0, xlims.1 + 1.0);
    p.gen_x.extend(
        inputs
            .iter()
            .copied()
            .filter(|x| *x >= input_lims.0 && *x <= input_lims.1),
    );
    p.func_x.extend(linspace(input_lims.0, input_lims.1, steps));
    fill_y(&mut p.gen_x, &mut p.gen_y);
    fill_y(&mut p.func_x, &mut p.func_y);
    let markersize = if p.gen_x.len() < 10_000 { 6.0 } else { 4.0 };

    plot_one(
        fg,
        p,
        &lin_out_file,
        &format!("{fn_name} {gen_name} (linear scale)"),
        markersize,
        false,
    );

    // Repeat for a pseudolog scale
    p.clear();
    let input_lims = (xlims_log.0 - 1.0, xlims_log.1 + 1.0);
    p.gen_x.extend(
        inputs
            .iter()
            .copied()
            .filter(|x| *x >= input_lims.0 && *x <= input_lims.1),
    );
    p.func_x
        .extend(pseudologspace(input_lims.0, input_lims.1, steps));
    fill_y(&mut p.gen_x, &mut p.gen_y);
    fill_y(&mut p.func_x, &mut p.func_y);
    let markersize = if p.gen_x.len() < 10_000 { 6.0 } else { 4.0 };

    plot_one(
        fg,
        p,
        &log_out_file,
        &format!("{fn_name} {gen_name} (log scale)"),
        markersize,
        true,
    );
}

fn plot_one(
    fg: &mut Figure,
    p: &mut Points,
    fpath: &Path,
    title: &str,
    markersize: f64,
    logscale: bool,
) {
    fg.clear_axes();

    // Increase resolution
    let scale = 4;
    let mut pre_commands =
        format!("set terminal pngcairo fontscale {scale} linewidth {scale} pointscale {scale}\n");

    // Show ~5% more, not the default of a full tick
    let (xmin_gen, xmax_gen) = input_range_in_domain(&p.gen_x, &p.gen_y);
    let (xmin_func, xmax_func) = input_range_in_domain(&p.func_x, &p.func_y);
    let xmin = xmin_gen.min(xmin_func);
    let xmax = xmax_gen.max(xmax_func);

    let xdiff = xmax - xmin;
    let xmin = xmin - (xdiff * 0.05);
    let xmax = xmax + (xdiff * 0.05);

    let ax = fg.axes2d();
    ax.lines(
        &p.func_x,
        &p.func_y,
        &[
            Caption("true function"),
            LineWidth(6.0),
            // Color `light-blue` with 60% alpha
            Color("#9aadd8e6".into()),
        ],
    );
    ax.points(
        &p.gen_x,
        &p.gen_y,
        &[
            Caption("checked inputs"),
            LineWidth(markersize),
            // Color `dark-blue` with 90% alpha
            Color("#e500008b".into()),
            PointSymbol('O'),
        ],
    );
    ax.set_x_range(Fix(xmin.into()), Fix(xmax.into()));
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
        // Show as 10^x
        ax.set_x_ticks(Some((Auto, 0)), &[Format("10^{%T}")], &[]);
        // Trick to show a pseudolog10 x scale (log10 that works fine for negative inputs)
        pre_commands +=
            "set nonlinear x via asinh(x/2.0)/log(10.0) inverse 2.0*sinh(x*log(10.0))\n";
    }
    fg.set_title(&escape_latex(title));
    fg.set_pre_commands(&pre_commands);
    fg.save_to_png(fpath, 600 * scale, 450 * scale).unwrap();
}

/// Return the min and max _inputs_ for which the _outputs_ are YaN. I.e. allow clamping
fn input_range_in_domain(xv: &[f32], yv: &[f32]) -> (f32, f32) {
    assert_eq!(xv.len(), yv.len());
    let ret = yv
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (!x.is_nan()).then_some(xv[i]))
        .fold((<f32>::NAN, <f32>::NAN), |(acc_min, acc_max), x| {
            (acc_min.min(x), acc_max.max(x))
        });
    assert!(!ret.0.is_nan());
    assert!(!ret.1.is_nan());
    ret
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

#!/usr/bin/env python3
"""Render the Stanford two-pass benchmark from four stanford_replay CSV files."""

import argparse
import csv
import math
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
from matplotlib import pyplot as plt
from matplotlib.lines import Line2D

PASSES = (
    ("grandsport", "Session 02", "1,245.500–1,247.500 s"),
    ("grandsport-same-turn-holdout", "Session 01", "993.500–995.500 s"),
)
COLUMNS = (
    "elapsed_s",
    "measured_forward_position_m",
    "measured_lateral_position_m",
    "simulated_forward_position_m",
    "simulated_lateral_position_m",
    "measured_lateral_speed_mps",
    "residual_lateral_speed_mps",
)
COLORS = {"Measured": "#1d2734", "Default": "#97581d", "Empirical tires": "#087e88"}
STYLES = {"Measured": "-", "Default": (0, (4, 2)), "Empirical tires": "-"}
MARKERS = {"Measured": "o", "Default": "s", "Empirical tires": "^"}


def load_trace(path):
    with path.open(newline="") as stream:
        rows = [
            tuple(float(row[key]) for key in COLUMNS) for row in csv.DictReader(stream)
        ]
    if len(rows) != 200 or any(
        row[0] != i / 100 or not all(map(math.isfinite, row))
        for i, row in enumerate(rows, 1)
    ):
        raise ValueError(f"Expected a complete two-second trace at 100 Hz in {path}")
    return dict(zip(COLUMNS, zip(*rows, strict=True), strict=True))


def trajectory(ax, trace, prefix, label):
    x = (0.0, *trace[f"{prefix}_forward_position_m"])
    y = (0.0, *trace[f"{prefix}_lateral_position_m"])
    ax.plot(x, y, color=COLORS[label], linestyle=STYLES[label], linewidth=2.15)
    ax.plot(x[-1], y[-1], color=COLORS[label], marker=MARKERS[label], markersize=5.3)
    return x[-1], y[-1]


def panel(path_ax, residual_ax, traces, session, extent):
    measured = traces["Default"]
    empirical = traces["Empirical tires"]
    for key in ("elapsed_s", *[k for k in COLUMNS if k.startswith("measured_")]):
        if measured[key] != empirical[key]:
            raise ValueError(f"Measured {key} differs between {session} traces")

    measured_end = trajectory(path_ax, measured, "measured", "Measured")
    path_ax.plot(
        0,
        0,
        marker="o",
        markerfacecolor="white",
        color=COLORS["Measured"],
        markersize=4.5,
    )
    path_ax.set_title(
        f"{session}   ·   {extent}", loc="left", fontsize=11, fontweight="bold", pad=12
    )
    path_ax.set(
        xlabel="Forward position (m)",
        ylabel="Lateral position (m)",
        xlim=(-3, 63),
        ylim=(-22, 4),
    )
    path_ax.set_aspect("equal", adjustable="box")
    path_ax.set_xticks(range(0, 61, 10))
    path_ax.set_yticks((-20, -10, 0))
    path_ax.text(
        0.04,
        0.46,
        "Final position error",
        color="#526071",
        transform=path_ax.transAxes,
        va="top",
        ha="left",
        fontsize=8.7,
    )
    for index, (label, trace) in enumerate(traces.items()):
        simulated_end = trajectory(path_ax, trace, "simulated", label)
        path_ax.plot(
            *zip(measured_end, simulated_end, strict=True),
            color=COLORS[label],
            linestyle=":",
            linewidth=1.25,
            alpha=0.75,
            zorder=1,
        )
        path_ax.text(
            0.04,
            0.46 - 0.13 * (index + 1),
            f"{label}   {math.dist(measured_end, simulated_end):.2f} m",
            color=COLORS[label],
            transform=path_ax.transAxes,
            va="top",
            ha="left",
            fontsize=9.4,
            fontweight="bold",
        )
        residual_ax.plot(
            trace["elapsed_s"],
            trace["residual_lateral_speed_mps"],
            color=COLORS[label],
            linestyle=STYLES[label],
            linewidth=1.9,
        )
    residual_ax.axhline(0, color="#83909e", linewidth=1.0)
    residual_ax.set(
        xlabel="Elapsed time (s)",
        ylabel="Lateral speed error (m/s)",
        xlim=(0, 2),
        ylim=(-1.65, 4.3),
    )
    residual_ax.set_xticks((0, 0.5, 1, 1.5, 2))
    residual_ax.set_yticks((-1, 0, 1, 2, 3, 4))


def render(traces_dir, output):
    plt.rcParams.update(
        {
            "font.family": "DejaVu Sans",
            "text.color": "#1d2734",
            "axes.labelcolor": "#354354",
            "axes.labelsize": 9.5,
            "axes.edgecolor": "#c2cbd4",
            "xtick.color": "#526071",
            "ytick.color": "#526071",
            "xtick.labelsize": 8.5,
            "ytick.labelsize": 8.5,
            "grid.color": "#e4e9ee",
            "grid.linewidth": 0.65,
        }
    )
    fig, axes = plt.subplots(
        2, 2, figsize=(11.1, 6.55), gridspec_kw={"height_ratios": (1.35, 1)}
    )
    fig.subplots_adjust(
        left=0.105, right=0.966, top=0.756, bottom=0.186, wspace=0.26, hspace=0.62
    )
    for axis in axes.flat:
        axis.set_axisbelow(True)
        axis.grid()
        axis.tick_params(length=3)
        axis.spines[["top", "right"]].set_visible(False)

    for column, (stem, session, window) in enumerate(PASSES):
        traces = {
            "Default": load_trace(traces_dir / f"{stem}-default.csv"),
            "Empirical tires": load_trace(traces_dir / f"{stem}-empirical.csv"),
        }
        panel(*axes[:, column], traces, session, window)

    fig.text(
        0.105,
        0.937,
        "Corvette Grand Sport 004 at Laguna Seca",
        fontsize=22,
        fontweight="bold",
    )
    fig.text(
        0.105,
        0.881,
        "Two held-out passes through the same turn · 11 August 2013 · 2 s each",
        fontsize=11,
        color="#526071",
    )
    legend = [
        Line2D(
            [0],
            [0],
            color=color,
            linestyle=STYLES[label],
            marker=MARKERS[label],
            linewidth=2,
            markersize=5,
            label=label,
        )
        for label, color in COLORS.items()
    ]
    fig.legend(
        handles=legend,
        loc="center left",
        bbox_to_anchor=(0.102, 0.833),
        ncol=3,
        frameon=False,
        fontsize=9.5,
        handlelength=3,
    )
    fig.text(
        0.105,
        0.091,
        "Position is in each pass’s measured starting frame. Speed error is simulated minus measured.",
        fontsize=8.8,
        color="#354354",
    )
    fig.text(
        0.105,
        0.058,
        "Data  Kegelman, Harbott & Gerdes (2016), 2013 Monterey Motorsports Reunion · Stanford Digital Repository",
        fontsize=8.1,
        color="#526071",
    )
    fig.text(
        0.105,
        0.033,
        "purl.stanford.edu/tt103jr6546 · Open Data Commons Attribution License 1.0",
        fontsize=8.1,
        color="#526071",
    )
    fig.savefig(output, dpi=240, facecolor="white")
    plt.close(fig)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "traces", type=Path, help="directory of the four replay CSV files"
    )
    parser.add_argument("output", type=Path, help="output PNG path")
    args = parser.parse_args()
    render(args.traces, args.output)

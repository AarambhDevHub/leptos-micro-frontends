use leptos::prelude::*;

const WIDTH: f64 = 640.0;
const HEIGHT: f64 = 220.0;
const PAD_LEFT: f64 = 8.0;
const PAD_BOTTOM: f64 = 24.0;
const PAD_TOP: f64 = 12.0;

/// One bar's position inside the SVG. Pure, so it can be tested.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn layout(values: &[f64]) -> Vec<Bar> {
    if values.is_empty() {
        return Vec::new();
    }
    let max = values.iter().cloned().fold(0.0_f64, f64::max).max(1.0);
    let inner_w = WIDTH - PAD_LEFT * 2.0;
    let inner_h = HEIGHT - PAD_BOTTOM - PAD_TOP;
    let slot = inner_w / values.len() as f64;
    let width = (slot * 0.7).max(1.0);

    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let height = (value / max) * inner_h;
            Bar {
                x: PAD_LEFT + slot * index as f64 + (slot - width) / 2.0,
                y: PAD_TOP + inner_h - height,
                width,
                height,
            }
        })
        .collect()
}

/// A dependency-free SVG bar chart. Colors come from the theme tokens.
#[component]
pub fn BarChart(
    #[prop(into)] values: Signal<Vec<f64>>,
    #[prop(into)] labels: Signal<Vec<String>>,
    #[prop(into)] description: String,
) -> impl IntoView {
    view! {
        <svg
            class="chart"
            viewBox=format!("0 0 {WIDTH} {HEIGHT}")
            role="img"
            aria-label=description
            preserveAspectRatio="xMidYMid meet"
        >
            {[0.0_f64, 0.5, 1.0]
                .into_iter()
                .map(|fraction| {
                    let y = PAD_TOP + (HEIGHT - PAD_BOTTOM - PAD_TOP) * fraction;
                    view! { <line class="grid-line" x1=PAD_LEFT x2=WIDTH - PAD_LEFT y1=y y2=y /> }
                })
                .collect_view()}
            {move || {
                let values = values.get();
                let labels = labels.get();
                let step = (values.len() / 7).max(1);
                layout(&values)
                    .into_iter()
                    .enumerate()
                    .map(|(index, bar)| {
                        let label = labels.get(index).cloned().unwrap_or_default();
                        let show_label = index % step == 0;
                        view! {
                            <rect class="bar" x=bar.x y=bar.y width=bar.width height=bar.height rx="2">
                                <title>{format!("{}: {}", label, values[index])}</title>
                            </rect>
                            {show_label
                                .then(|| {
                                    view! {
                                        <text x=bar.x + bar.width / 2.0 y=HEIGHT - 6.0 text-anchor="middle">
                                            {label.clone()}
                                        </text>
                                    }
                                })}
                        }
                    })
                    .collect_view()
            }}
        </svg>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tallest_value_fills_the_plot() {
        let bars = layout(&[10.0, 5.0]);
        assert_eq!(bars.len(), 2);
        assert!(bars[0].height > bars[1].height);
        assert!((bars[1].height * 2.0 - bars[0].height).abs() < 1e-9);
        assert!(bars[0].y >= 0.0 && bars[0].x >= 0.0);
        assert!(bars.iter().all(|b| b.x + b.width <= WIDTH));
    }

    #[test]
    fn empty_and_zero_data_do_not_panic() {
        assert!(layout(&[]).is_empty());
        let zero = layout(&[0.0, 0.0]);
        assert!(zero.iter().all(|b| b.height == 0.0));
    }
}

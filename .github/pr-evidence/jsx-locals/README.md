# Function-local JSX constants

Public fixture `fixtures/jsx-locals`. Native Chrome and the mounted archive were compared at both viewports. Ten caller-text saves were observed inside both submit buttons.

| Viewport | Plain button | Stacked button | Saves inside the button | Median / p95 |
| --- | --- | --- | ---: | ---: |
| 1440×920 | Notice 09! | Notice 09!Notice 09! | 10/10 | 66.6 / 79.8 ms |
| 390×844 | Notice 09! | Notice 09!Notice 09! | 10/10 | 58.5 / 82.9 ms |

Raw trials: 24 (limit 66). The caller text is the button's own text, with the fragment's `small` mark, on both the false arm and the strong true arm.

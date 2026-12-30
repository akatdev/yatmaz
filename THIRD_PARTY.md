# Third-party material

Yatmaz Active Ragdoll itself is under the [MIT License](LICENSE). One file holds adapted data under another licence, and the build downloads libraries that keep their own.

## In this repository

**`core/src/gait/taken.rs`**: average curves of an ordinary walk, worked out from the "Neutral" style of the 100STYLE dataset by Ian Mason, Sebastian Starke and Taku Komura (2022), <https://doi.org/10.5281/zenodo.8127870>. Licence: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The recordings were averaged and resampled, and are not included. If you pass this file on, keep the credit.

## Downloaded when you build

| Library | Licence |
|---|---|
| [Rapier, Parry, nalgebra, simba](https://github.com/dimforge/rapier) | Apache-2.0 |
| [three.js](https://github.com/mrdoob/three.js) | MIT |
| [Playwright](https://github.com/microsoft/playwright) (page test only) | Apache-2.0 |
| Other Rust crates in `Cargo.lock` | MIT, Apache-2.0, Zlib, Unlicense or Unicode-3.0 |

If you publish a built page or program, include the licence texts of the libraries it contains.

The page loads the Inter typeface (SIL OFL 1.1) from Google Fonts.

# Contributing to Text and fonts

This repository mirrors [`components/browser-text`](https://github.com/pramit-maity/waypoint-browser/tree/main/components/browser-text) in Waypoint Browser. Open one pull request here for a change confined to this component. If the change crosses component boundaries, use the [browser repository](https://github.com/pramit-maity/waypoint-browser) and list the affected folders. The copies are synchronized manually.

## First issue or pull request

Add a mixed Bengali and Latin example. Check a hit near the start and end of a cluster, then include the expected byte ranges.

1. Check for an existing issue. Include the operating system, build or commit, steps to reproduce, expected result and actual result. Use synthetic data and remove personal details from logs.
2. Fork the repository and create a branch from `main`. Keep the change focused. If behavior changes, add a small regression test with the fix.
3. Run the relevant tests. List the commands, results and any checks you could not run. For rendering changes include a before-and-after capture at the same viewport, scale and font settings.
4. Open a pull request with the reason for the change. Keep upstream notices intact and identify the source and license of any new dependency or asset.

## Testing

From the component root, run the following command with the Rust toolchain and platform dependencies listed in the [README](README.md#try-it).

```sh
cargo test --locked
```

For a desktop integration check, follow the [browser build guide](https://github.com/pramit-maity/waypoint-browser/blob/main/BUILD.md). Use a temporary profile and test pages without personal data. Avoid posting credentials, private URLs or security-sensitive reproduction details in public issues.

## Rights and attribution

By submitting an original contribution for inclusion, you agree to the [Waypoint Community License](LICENSE). This permits free sharing with credit and restricts resale. Contributions to separately licensed files follow their own terms. Submit only work you have permission to contribute. Keep original credits and mark any changes to upstream files. You retain rights in your own contribution.

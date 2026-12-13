# Test fixtures

`node scripts/create-fixture.mjs` generates an original, rights-cleared five-slide PPTX containing editable text, speaker notes, a genuine group, chart, and Unicode. Its scripts are in `fixtures/scripts.json`. It makes no product-performance claims. LibreOffice renders the fixture into a PDF for direct PDF import checks.

`npm test` tests the render protocol's trust boundary. `cargo test -p studio-core --lib` tests archive safety, relationship resolution and cumulative sample/frame calculations. Native model parity/inference tests require assets and are opt-in. The feasibility CLI measures actual Mini inference and checks actual codec output; files under artifacts are generated evidence, not golden source fixtures.

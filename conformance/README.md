# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case in `cases/` through
symfony/workflow and writes the results to `fixtures/`. The Rust tests compare the package's
output with those fixtures.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project that pins symfony/workflow v8.2.2
├── fixtures/    PHP's output, generated and committed, with provenance
└── generate.sh  the regeneration command named in parity.toml
```

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

Never edit a fixture by hand. The php-parity skill describes cases, diffs and differences from PHP.

Each entry in the nets fixture counts as one scenario, including six apply attempts and six diagram outputs. The PHP generator also accepts a count for a larger deterministic JSON Lines corpus. From the repository root, run the following with PHP 8.5 and the locked Composer dependencies installed.

```sh
php conformance/php/generate.php 2000 > /tmp/workflow-nets.jsonl
NETS=/tmp/workflow-nets.jsonl cargo test --features graphviz --test parity
```

The Go runner accepts the same file via the NETS environment variable.

The corpus varies directions and transition modes, graph metadata, escaped labels, weighted arcs, self loops, repeated names and guard outcomes. It uses a fixed graph title and the default PlantUML skin. Unit tests cover configuration errors separately.

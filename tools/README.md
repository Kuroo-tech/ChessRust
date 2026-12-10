# Specification checks (development only)

Run from the extracted project root:

```sh
python -m pip install 'jsonschema>=4.22,<5'
python tools/check_spec.py
```

Use a project-local virtual environment if needed. Record the actual dependency version in Task 1; lock the chosen validator for reproducible CI. A maintained equivalent Rust validator is acceptable when it passes the same checks. This tool is never shipped in the application and is not a runtime dependency.

The validator checks the local Draft 2020-12 schemas and reference closure, manifest structure, task IDs/titles/dependencies/contract and schema links, roadmap consistency, DAG closure, preview independence, acceptance IDs, Markdown links, and synthetic positive/negative structural fixtures. Fixtures are deliberately not genuine signatures, legal-game adjudications or application evidence. No network schema resolution or automatic deployment. Do not turn these results into task completion claims. Reuse this check during implementation, extending it with semantic Rust/DTO tests and genuine runtime evidence at the owning tasks.

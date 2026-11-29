# Dead-code evidence

Only if all these conditions are true, delete the candidate:

1. No path needs the candidate across:
   - production code or tests
   - build scripts or manifests
   - CLI dispatch, serialization, or migrations
   - assets or documentation
2. No feature gate, generated include, manifest, or string-based path reaches
   it.
3. No approved contract keeps it for a later phase.
4. Removal leaves no invalid reference and does not break a public contract.
5. The narrowest affected checks pass after removal.

# Ward Single Source Report

### Result

- **Does the checker fail on the current mismatch before your fix?**
  Yes, the script reported the following mismatches:
  ```
  Mismatch in Ward 10:
    Canonical: Ivy|COMING SOON|Short moving pictures, thirty seconds at a time.
    Frontend:  Ivy|FORETOLD|Short moving pictures, thirty seconds at a time.
  ... (similar errors for Treasury, Patronage, Faire)
  Mismatch in Ward 18:
    Canonical: Forge|INTEGRATION IN DEVELOPMENT|Self-hosted git, one repo per identity.
    Frontend:  Forge|IN DEVELOPMENT|Self-hosted git, one repo per identity.
  Ward data mismatch detected.
  ```
- **Mismatches found:**
  The frontend was using `FORETOLD` for the `coming_soon` status, and it was missing the `INTEGRATION IN DEVELOPMENT` status label.
- **`npm run build` result after reconciliation:**
  ```
  ✓ built
  ```
- **Checker exit code after reconciliation:** 0
- **CI step added:**
  ```yaml
        - name: Guard Ward data against drift
          run: ./scripts/check-ward-data.sh
  ```

### Remaining
- None. The system is now guarded against future Ward data drift.

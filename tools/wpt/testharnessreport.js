// Phai Browser's WPT runner's own report, mounted over the suite's by tools/wptserve.py
// (the same as REPORT in crates/phai-browser/src/wpt.rs): every subtest's result kept
// where the runner reads it.
add_completion_callback(function (tests, status) {
  window.__wpt = { status: status.status, message: status.message || '',
    tests: tests.map(function (t) { return [t.name, t.status, t.message || '']; }) };
});

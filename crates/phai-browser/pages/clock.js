// Phai Browser's logo is a clock (the owner, 2026-12-10: "get เวลาจริงในเครื่องเลย"): on its own
// pages its three bamboo leaves show this computer's time. The hour and minute leaves creep on; the
// second leaf steps each second, a little past and back, settled in a quarter of a second, as a
// clock's hand does (only the step, no spring, when the person asks for less motion).
// What if: every angle is read from Date each time, never added up, so a tab left asleep, a clock
// set again or a new time zone is right at the next step; the leaves stand at 10:10 in the CSS
// until this runs, and stay there if it cannot; a page with no clock, or one taken away, stops it;
// it wakes about sixty times a second only during the quarter second the leaf moves, else once a
// second, and not at all while the page is hidden (the next showing puts it right).
(function () {
  var clocks = document.querySelectorAll('.clock');
  if (!clocks.length) return;
  var still = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  var spring = [[0, 0], [50, 1.25], [110, 0.88], [170, 1.05], [230, 1]];
  function ease(ms) {
    if (still) return 1;
    for (var i = 1; i < spring.length; i++) {
      if (ms < spring[i][0]) {
        var a = spring[i - 1], b = spring[i];
        return a[1] + (b[1] - a[1]) * (ms - a[0]) / (b[0] - a[0]);
      }
    }
    return 1;
  }
  // degrees from twelve, clockwise; a leaf is drawn pointing to three
  function turn(el, deg) { if (el) el.style.transform = 'rotate(' + (deg - 90).toFixed(2) + 'deg)'; }
  var timer = 0;
  function frame() {
    clearTimeout(timer);
    if (document.hidden) return;
    var d = new Date(), ms = d.getMilliseconds(), s = d.getSeconds(), m = d.getMinutes(), h = d.getHours() % 12;
    var alive = 0;
    for (var i = 0; i < clocks.length; i++) {
      var c = clocks[i];
      if (!c.isConnected) continue;
      alive++;
      turn(c.querySelector('.hour'), (h + m / 60 + s / 3600) * 30);
      turn(c.querySelector('.minute'), (m + s / 60) * 6);
      turn(c.querySelector('.second'), (s - 1 + ease(ms)) * 6);
    }
    if (!alive) return;
    timer = setTimeout(frame, !still && ms < 240 ? 16 : 1000 - ms + 2);
  }
  document.addEventListener('visibilitychange', frame);
  frame();
})();

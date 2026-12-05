// The home page: the Copy buttons (the Cargo.toml line, at the top and the
// end, and the code sample), and the live demo's
// app, look and theme switches. The demo runs the gallery's browser build
// (/gallery/) with ?story=, ?look=, ?theme= and ?dark=, and reloads it when
// a switch or the site's appearance changes.
(function () {
  document.querySelectorAll('[data-copy-box]').forEach(function (box) {
    var button = box.querySelector('[data-copy]');
    var text = box.querySelector('[data-copy-text]');
    if (!button || !text || !navigator.clipboard) return;
    button.addEventListener('click', function () {
      navigator.clipboard.writeText(text.textContent.trim()).then(function () {
        button.textContent = 'Copied';
        setTimeout(function () { button.textContent = 'Copy'; }, 1600);
      });
    });
  });

  var demo = document.querySelector('[data-demo]');
  if (!demo) return;
  var frame = demo.querySelector('iframe');
  var select = demo.querySelector('[data-theme]');
  var state = { app: 'test-music', look: 'fastframe', theme: '' };

  function dark() {
    return document.documentElement.classList.contains('dark');
  }
  // Narrow screens show a still instead (see fastframe.css).
  var wide = window.matchMedia('(min-width: 761px)');
  function load() {
    if (!wide.matches) return;
    var query = 'story=' + state.app + '&look=' + state.look + '&dark=' + (dark() ? 1 : 0);
    if (state.theme) query += '&theme=' + state.theme;
    var src = (demo.getAttribute('data-gallery') || '/gallery/') + '?' + query;
    if (frame.getAttribute('src') !== src) frame.setAttribute('src', src);
  }
  function group(attribute, key) {
    var buttons = demo.querySelectorAll('[' + attribute + ']');
    buttons.forEach(function (button) {
      button.addEventListener('click', function () {
        state[key] = button.getAttribute(attribute);
        buttons.forEach(function (other) {
          other.setAttribute('aria-pressed', other === button ? 'true' : 'false');
        });
        load();
      });
    });
  }
  group('data-app', 'app');
  group('data-look', 'look');
  if (select) {
    select.addEventListener('change', function () {
      state.theme = select.value;
      load();
    });
  }
  window.addEventListener('vp:appearance-change', load);
  if (wide.addEventListener) wide.addEventListener('change', load);
  load();
})();

// The bigger components (dock, diff, code editor), each running its gallery
// story in a frame of its own. Like the demo, only on wide screens, and
// reloaded when the site's appearance changes.
(function () {
  var frames = Array.prototype.slice.call(document.querySelectorAll('iframe.ff-live-frame'));
  var demo = document.querySelector('[data-demo]');
  if (!frames.length) return;
  var base = (demo && demo.getAttribute('data-gallery')) || '/gallery/';
  var wide = window.matchMedia('(min-width: 761px)');
  function load() {
    if (!wide.matches) return;
    var dark = document.documentElement.classList.contains('dark') ? 1 : 0;
    frames.forEach(function (frame) {
      var src = base + '?story=' + frame.getAttribute('data-story') + '&dark=' + dark;
      if (frame.getAttribute('src') !== src) frame.setAttribute('src', src);
    });
  }
  window.addEventListener('vp:appearance-change', load);
  if (wide.addEventListener) wide.addEventListener('change', load);
  load();
})();

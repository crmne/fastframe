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

// The component browser: it runs the selected story in one frame, which
// reloads with the story, the look, the theme and the site's appearance.
// The gallery takes its story only from the address, so a new story is a
// new src. Like the demo, only on wide screens; phones follow the links
// instead.
(function () {
  var wide = window.matchMedia('(min-width: 761px)');
  function dark() {
    return document.documentElement.classList.contains('dark');
  }
  function gallery(root, state) {
    var query = 'story=' + state.story;
    if (state.look) query += '&look=' + state.look;
    query += '&dark=' + (dark() ? 1 : 0);
    if (state.theme) query += '&theme=' + state.theme;
    return (root.getAttribute('data-gallery') || '/gallery/') + '?' + query;
  }
  function live(root, state, picks, show) {
    var frame = root.querySelector('iframe');
    function load() {
      show();
      if (!wide.matches) return;
      var src = gallery(root, state);
      if (frame.getAttribute('src') !== src) frame.setAttribute('src', src);
    }
    picks.forEach(function (pick) {
      pick.addEventListener('click', function (event) {
        // Phones, and a click meant for a new tab, follow the link.
        if (!wide.matches || event.metaKey || event.ctrlKey || event.shiftKey || event.button) return;
        event.preventDefault();
        state.story = pick.getAttribute('data-story');
        load();
      });
    });
    var looks = root.querySelectorAll('[data-look]');
    looks.forEach(function (button) {
      button.addEventListener('click', function () {
        state.look = button.getAttribute('data-look');
        looks.forEach(function (other) {
          other.setAttribute('aria-pressed', other === button ? 'true' : 'false');
        });
        load();
      });
    });
    var select = root.querySelector('[data-theme]');
    if (select) {
      select.addEventListener('change', function () {
        state.theme = select.value;
        load();
      });
    }
    window.addEventListener('vp:appearance-change', load);
    if (wide.addEventListener) wide.addEventListener('change', load);
    load();
  }

  var browse = document.querySelector('[data-browse]');
  if (browse) {
    var links = Array.prototype.slice.call(browse.querySelectorAll('a[data-story]'));
    var current = browse.querySelector('a[aria-current]') || links[0];
    var state = { story: current.getAttribute('data-story'), look: 'fastframe', theme: '' };
    var name = browse.querySelector('[data-browse-name]');
    var description = browse.querySelector('[data-browse-description]');
    var page = browse.querySelector('[data-browse-page]');
    var full = browse.querySelector('[data-browse-full]');
    live(browse, state, links, function () {
      links.forEach(function (link) {
        if (link.getAttribute('data-story') === state.story) {
          link.setAttribute('aria-current', 'true');
          name.textContent = link.textContent;
          description.textContent = link.getAttribute('data-description');
          page.setAttribute('href', link.getAttribute('href'));
        } else {
          link.removeAttribute('aria-current');
        }
      });
      full.setAttribute('href', gallery(browse, state));
    });
  }

})();

// The bigger components (dock, diff, code editor), each running its gallery
// story in a frame of its own. Like the demo, only on wide screens, and
// reloaded when the site's appearance changes.
(function () {
  var frames = Array.prototype.slice.call(document.querySelectorAll('iframe.ff-live-frame[data-story]'));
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

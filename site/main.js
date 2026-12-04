// PanePilot landing page — scroll behaviour: reveals, the pinned arrangement
// story, section progress and a light parallax on the hero screenshot.

(function () {
  var doc = document.documentElement;
  var reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  var canObserve = 'IntersectionObserver' in window;

  doc.classList.add('js');

  var reveals = Array.prototype.slice.call(document.querySelectorAll('[data-reveal]'));
  var steps = Array.prototype.slice.call(document.querySelectorAll('.story-step'));
  var dots = Array.prototype.slice.call(document.querySelectorAll('.story-dots i'));
  var display = document.getElementById('display');
  var bar = document.getElementById('progress');
  var shot = document.querySelector('.hero-shot img');
  var links = Array.prototype.slice.call(document.querySelectorAll('.nav-links a'));

  /* Reveal on scroll ------------------------------------------------------ */

  if (!reduce && canObserve) {
    var revealObserver = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (!entry.isIntersecting) return;
        entry.target.classList.add('is-in');
        revealObserver.unobserve(entry.target);
      });
    }, { threshold: 0.12, rootMargin: '0px 0px -6% 0px' });

    reveals.forEach(function (el) { revealObserver.observe(el); });
  } else {
    reveals.forEach(function (el) { el.classList.add('is-in'); });
  }

  /* Pinned arrangement story --------------------------------------------- */

  function setFrame(frame) {
    if (display && display.dataset.state !== frame) {
      display.dataset.state = frame;
    }
    dots.forEach(function (dot) {
      dot.classList.toggle('is-on', dot.dataset.dot === frame);
    });
    steps.forEach(function (step) {
      step.classList.toggle('is-active', step.dataset.step === frame);
    });
  }

  var story = display ? display.closest('.section') : null;

  // The frame is the step nearest the middle of the viewport, so a fast
  // scroll or a jump never leaves the visual on a stale frame.
  function updateStory() {
    if (!display || !story || !steps.length) return;

    var box = story.getBoundingClientRect();
    if (box.bottom < 0 || box.top > window.innerHeight) return;

    var middle = window.innerHeight / 2;
    var best = null;
    var bestDistance = Infinity;

    for (var i = 0; i < steps.length; i++) {
      var rect = steps[i].getBoundingClientRect();
      var distance = Math.abs(rect.top + rect.height / 2 - middle);
      if (distance < bestDistance) {
        bestDistance = distance;
        best = steps[i];
      }
    }

    if (best) setFrame(best.dataset.step);
  }

  /* Progress, active section, parallax ----------------------------------- */

  var ticking = false;

  function update() {
    ticking = false;
    var y = window.pageYOffset || doc.scrollTop;
    var max = doc.scrollHeight - window.innerHeight;

    if (bar) {
      bar.style.transform = 'scaleX(' + (max > 0 ? Math.min(y / max, 1) : 0) + ')';
    }

    if (links.length) {
      var active = null;
      links.forEach(function (link) {
        var section = document.querySelector(link.getAttribute('href'));
        if (section && section.getBoundingClientRect().top <= 160) active = link;
      });
      links.forEach(function (link) {
        link.classList.toggle('is-active', link === active);
      });
    }

    if (!reduce && shot) {
      // A slight push-in as the hero leaves; scaling keeps the frame filled.
      var zoom = 1 + Math.min(y, 420) * 0.000045;
      shot.style.transform = 'scale(' + zoom.toFixed(4) + ')';
    }

    updateStory();
  }

  function onScroll() {
    if (ticking) return;
    ticking = true;
    window.requestAnimationFrame(update);
  }

  window.addEventListener('scroll', onScroll, { passive: true });
  window.addEventListener('resize', onScroll);
  update();
})();

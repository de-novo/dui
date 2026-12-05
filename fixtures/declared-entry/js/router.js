(function () {
  window.Router = function (routes) {
    function current() {
      const hash = window.location.hash.replace(/^#/, "");
      return hash || "/";
    }
    function select() {
      const route = routes[current()];
      if (route) route();
    }
    return {
      init(route) {
        window.addEventListener("hashchange", select);
        if (!window.location.hash && route) {
          const initial = routes[route];
          if (initial) initial();
        } else {
          select();
        }
      },
    };
  };
})();

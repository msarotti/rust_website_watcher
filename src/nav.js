(() => {
  const NAV_ITEMS = [
    { href: "/", label: "Home", aliases: ["/index.html"] },
    { href: "/checker", label: "Link Desk", aliases: ["/checker/"] },
    { href: "/fuel", label: "Prezzi Carburanti", aliases: ["/fuel/"] },
    { href: "/keep", label: "Keep", aliases: ["/keep/"] }
  ];

  const NAV_STYLESHEET_HREF = "/assets/nav.css";

  function normalizePath(pathname) {
    if (!pathname || pathname === "/") return "/";
    return pathname.endsWith("/") ? pathname.slice(0, -1) : pathname;
  }

  function isItemActive(item, currentPath) {
    const normalized = normalizePath(currentPath);
    if (normalizePath(item.href) === normalized) {
      return true;
    }
    return (item.aliases || []).some((alias) => normalizePath(alias) === normalized);
  }

  class AppNav extends HTMLElement {
    connectedCallback() {
      if (this.shadowRoot) return;

      const root = this.attachShadow({ mode: "open" });

      const stylesheet = document.createElement("link");
      stylesheet.rel = "stylesheet";
      stylesheet.href = NAV_STYLESHEET_HREF;

      const nav = document.createElement("nav");
      nav.setAttribute("aria-label", "Navigazione principale");

      const tabs = document.createElement("div");
      tabs.className = "nav-tabs";

      const currentPath = this.getAttribute("current") || window.location.pathname;

      for (const item of NAV_ITEMS) {
        const link = document.createElement("a");
        link.className = "nav-tab";
        link.href = item.href;
        link.textContent = item.label;

        if (isItemActive(item, currentPath)) {
          link.classList.add("active");
          link.setAttribute("aria-current", "page");
        }

        tabs.appendChild(link);
      }

      const extraWrap = document.createElement("div");
      extraWrap.className = "nav-extra";
      const slot = document.createElement("slot");
      slot.name = "extra";
      extraWrap.appendChild(slot);

      nav.append(tabs, extraWrap);
      root.append(stylesheet, nav);
    }
  }

  if (!customElements.get("app-nav")) {
    customElements.define("app-nav", AppNav);
  }
})();

(() => {
  const NAV_ITEMS = [
    { href: "/", label: "Home", aliases: ["/index.html"] },
    { href: "/checker", label: "Link Desk", aliases: ["/checker/"] },
    { href: "/fuel", label: "Prezzi Carburanti", aliases: ["/fuel/"] }
  ];

  const STYLES = `
    :host {
      display: block;
      margin-bottom: 24px;
    }

    nav {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      flex-wrap: wrap;
    }

    .nav-tabs {
      display: inline-flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 6px;
      padding: 4px;
      background: var(--surface, #141720);
      border: 1px solid var(--border, #252b3b);
      border-radius: 999px;
      box-shadow: 0 6px 20px rgba(0, 0, 0, 0.25);
    }

    .nav-tab {
      text-decoration: none;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, Helvetica, Arial, sans-serif;
      font-size: 13px;
      font-weight: 600;
      color: var(--text-muted, #8b95a7);
      padding: 6px 14px;
      border-radius: 999px;
      transition: background 0.15s ease, color 0.15s ease;
      white-space: nowrap;
    }

    .nav-tab:hover {
      color: var(--text, #f3f4f6);
      background: var(--surface-elevated, #1a1e2a);
    }

    .nav-tab.active {
      background: var(--accent, #f59e0b);
      color: var(--accent-ink, #14110b);
    }

    .nav-extra {
      display: inline-flex;
      align-items: center;
      gap: 8px;
    }

    @media (max-width: 560px) {
      nav {
        gap: 10px;
      }
      .nav-tab {
        font-size: 12.5px;
        padding: 6px 11px;
      }
    }
  `;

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

      const styleEl = document.createElement("style");
      styleEl.textContent = STYLES;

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
      root.append(styleEl, nav);
    }
  }

  if (!customElements.get("app-nav")) {
    customElements.define("app-nav", AppNav);
  }
})();

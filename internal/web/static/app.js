(() => {
  "use strict";

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

  /* ---------- Mobile sidebar ---------- */
  const sidebar = $("#sidebar");
  const scrim = $(".sidebar-scrim");

  function setSidebar(open) {
    if (!sidebar || !scrim) return;
    sidebar.classList.toggle("open", open);
    scrim.classList.toggle("open", open);
    document.body.classList.toggle("sidebar-open", open);
    const toggle = $("[data-sidebar-toggle]");
    if (toggle) toggle.setAttribute("aria-expanded", open ? "true" : "false");
  }

  $$("[data-sidebar-toggle]").forEach((button) => {
    button.addEventListener("click", () => setSidebar(!sidebar.classList.contains("open")));
  });
  $$("[data-sidebar-close]").forEach((node) => {
    node.addEventListener("click", () => setSidebar(false));
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") setSidebar(false);
  });

  /* ---------- Toasts ---------- */
  function wireDismiss(root = document) {
    $$("[data-dismiss]", root).forEach((button) => {
      if (button.dataset.dismissWired) return;
      button.dataset.dismissWired = "1";
      button.addEventListener("click", () => {
        const toast = button.closest(".toast");
        if (!toast) return;
        toast.classList.add("toast-leaving");
        window.setTimeout(() => toast.remove(), 200);
      });
    });
  }
  wireDismiss();

  function showToast(message, tone = "success") {
    const region = $("#toast-region");
    if (!region) return;
    const toast = document.createElement("div");
    toast.className = "toast" + (tone === "error" ? " toast-error" : "");
    toast.setAttribute("role", tone === "error" ? "alert" : "status");

    const icon = document.createElement("span");
    icon.className = "toast-icon";
    icon.textContent = tone === "error" ? "!" : "✓";
    icon.setAttribute("aria-hidden", "true");

    const text = document.createElement("span");
    text.className = "toast-message";
    text.textContent = message;

    const close = document.createElement("button");
    close.type = "button";
    close.className = "toast-close";
    close.setAttribute("aria-label", "Dismiss");
    close.textContent = "×";
    close.addEventListener("click", () => {
      toast.classList.add("toast-leaving");
      window.setTimeout(() => toast.remove(), 200);
    });

    toast.append(icon, text, close);
    region.appendChild(toast);
    window.setTimeout(() => {
      toast.classList.add("toast-leaving");
      window.setTimeout(() => toast.remove(), 220);
    }, 4600);
  }

  /* ---------- Password visibility ---------- */
  $$("[data-password-toggle]").forEach((button) => {
    button.addEventListener("click", () => {
      const input = $(button.dataset.passwordToggle);
      if (!input) return;
      const show = input.type === "password";
      input.type = show ? "text" : "password";
      button.textContent = show ? "Hide" : "Show";
      button.setAttribute("aria-pressed", show ? "true" : "false");
      button.setAttribute("aria-label", show ? "Hide password" : "Show password");
      input.focus({ preventScroll: true });
      try {
        input.setSelectionRange(input.value.length, input.value.length);
      } catch (_) {
        /* some input types do not support selection ranges */
      }
    });
  });

  /* ---------- Auto-submit sort selects ---------- */
  $$("select[data-auto-submit]").forEach((select) => {
    select.addEventListener("change", () => {
      if (select.form) select.form.requestSubmit();
    });
  });

  /* ---------- Clickable table rows ---------- */
  document.addEventListener("click", (event) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    if (event.target.closest("a, button, input, select, textarea, label, form")) return;
    const row = event.target.closest("tr[data-href]");
    if (row) window.location.assign(row.dataset.href);
  });

  /* ---------- Destructive confirmations ---------- */
  document.addEventListener("submit", (event) => {
    const form = event.target.closest("form[data-confirm]");
    if (!form) return;
    if (!window.confirm(form.dataset.confirm || "Are you sure?")) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
  });

  /* ---------- Kanban drag and drop ---------- */
  const board = $("[data-board]");
  if (board) {
    let dragged = null;

    const clearDragState = () => {
      $$(".deal-card.dragging", board).forEach((card) => card.classList.remove("dragging"));
      $$(".board-drop.drag-over", board).forEach((zone) => zone.classList.remove("drag-over"));
    };

    const updateColumnCounts = () => {
      $$(".board-col", board).forEach((column) => {
        const drop = $(".board-drop", column);
        const count = $("[data-count]", column);
        const empty = $(".board-empty", drop);
        if (!drop || !count) return;
        const total = $$(".deal-card", drop).length;
        count.textContent = String(total);
        if (empty) empty.hidden = total > 0;
      });
    };

    const moveCard = async (card, zone) => {
      const oppID = card.dataset.oppId;
      const fromStage = card.dataset.stageId;
      const toStage = zone.dataset.stageId;
      if (!oppID || !toStage || fromStage === toStage) return;

      const csrf = $('meta[name="csrf-token"]')?.getAttribute("content") || "";
      const title = $(".deal-title", card)?.textContent?.trim() || "Opportunity";
      card.classList.add("is-saving");

      try {
        const response = await fetch(`/opportunities/${encodeURIComponent(oppID)}/stage`, {
          method: "POST",
          credentials: "same-origin",
          headers: {
            "Content-Type": "application/json",
            "X-CSRF-Token": csrf,
          },
          body: JSON.stringify({ stageId: toStage }),
        });

        if (!response.ok) {
          let message = "Could not move the opportunity. Please try again.";
          try {
            const payload = await response.json();
            if (payload && payload.error) message = payload.error;
          } catch (_) {
            /* keep the generic message */
          }
          throw new Error(message);
        }

        const empty = $(".board-empty", zone);
        zone.insertBefore(card, empty);
        card.dataset.stageId = toStage;
        updateColumnCounts();
        showToast(`Moved “${title}” to ${zone.dataset.stageName || "the new stage"}.`);
      } catch (error) {
        showToast(error instanceof Error ? error.message : "Could not move the opportunity.", "error");
      } finally {
        card.classList.remove("is-saving");
      }
    };

    $$(".deal-card", board).forEach((card) => {
      card.addEventListener("dragstart", (event) => {
        dragged = card;
        card.classList.add("dragging");
        if (event.dataTransfer) {
          event.dataTransfer.effectAllowed = "move";
          event.dataTransfer.setData("text/plain", card.dataset.oppId || "");
        }
      });
      card.addEventListener("dragend", () => {
        dragged = null;
        clearDragState();
      });
    });

    $$(".board-drop", board).forEach((zone) => {
      zone.addEventListener("dragover", (event) => {
        if (!dragged) return;
        event.preventDefault();
        if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
        if (dragged.dataset.stageId !== zone.dataset.stageId) zone.classList.add("drag-over");
      });
      zone.addEventListener("dragleave", (event) => {
        if (!zone.contains(event.relatedTarget)) zone.classList.remove("drag-over");
      });
      zone.addEventListener("drop", (event) => {
        event.preventDefault();
        const card = dragged;
        zone.classList.remove("drag-over");
        if (card) moveCard(card, zone);
      });
    });
  }
})();

/**
 * Vedic Astrology Suite - Frontend Interactive Logic
 * Handles SVG Kundali (North & South Indian), Shodashvargas, Tabs, Dashas, Profiles & APIs
 */

// Application State
const state = {
  currentData: null,
  chartStyle: "north", // "north" or "south"
  selectedChart: "D1",
  selectedPrastharaPlanet: "Sun",
  profiles: [],
  activeProfileId: "profile-default",
  dobOnlyData: null,
  dobOnlyMarkdown: "",
  dataEpoch: 0
};

const ZODIAC_NAMES = ["Aries", "Taurus", "Gemini", "Cancer", "Leo", "Virgo", "Libra", "Scorpio", "Sagittarius", "Capricorn", "Aquarius", "Pisces"];

// Initialization
document.addEventListener("DOMContentLoaded", () => {
  setupEventListeners();
  loadProfiles();
  fetchDefaultHoroscope();
});

function setupEventListeners() {
  // North / South style pills (hero + anywhere else)
  document.querySelectorAll("[data-style]").forEach(pill => {
    pill.addEventListener("click", () => setChartStyle(pill.getAttribute("data-style")));
  });

  // Hero CTAs
  document.getElementById("btn-hero-cta").addEventListener("click", () => {
    calculateFromForm();
    document.getElementById("tab-charts").scrollIntoView({ behavior: "smooth" });
  });
  document.getElementById("btn-hero-form").addEventListener("click", () => {
    document.getElementById("birth-details").scrollIntoView({ behavior: "smooth" });
  });

  // Export: download .md / copy-for-AI
  document.getElementById("btn-download-md").addEventListener("click", downloadMarkdown);
  document.getElementById("btn-copy-ai").addEventListener("click", (e) => copyForAI(e.currentTarget));

  // Scrollspy for the section pills
  const spy = () => {
    const links = document.querySelectorAll(".section-nav .nav-link");
    if (!links.length) return;
    let current = "tab-charts";
    document.querySelectorAll(".report-section").forEach(sec => {
      if (sec.getBoundingClientRect().top <= 140) current = sec.id;
    });
    links.forEach(l => l.classList.toggle("active", l.getAttribute("href") === "#" + current));
  };
  window.addEventListener("scroll", spy, { passive: true });

  // Chart Selector
  document.getElementById("select-chart").addEventListener("change", (e) => {
    state.selectedChart = e.target.value;
    const chartName = e.target.options[e.target.selectedIndex].text;
    document.getElementById("current-chart-title").textContent = chartName;
    document.getElementById("badge-chart-name").textContent = e.target.value;
    renderCharts();
  });

  // Prastharashtakvarga Planet Selector
  document.getElementById("select-prasthara-planet").addEventListener("change", (e) => {
    state.selectedPrastharaPlanet = e.target.value;
    renderPrastharaTable();
  });

  // Form Submit
  document.getElementById("horoscope-form").addEventListener("submit", (e) => {
    e.preventDefault();
    calculateFromForm();
  });

  // "No birth time" toggle (main form + profile modal)
  const mainUnknown = document.getElementById("input-time-unknown");
  if (mainUnknown) {
    mainUnknown.addEventListener("change", () => syncTimeUnknown(mainUnknown.checked, "input-time"));
  }
  const modalUnknown = document.getElementById("m-time-unknown");
  if (modalUnknown) {
    modalUnknown.addEventListener("change", () => syncTimeUnknown(modalUnknown.checked, "m-time"));
  }

  // Print Report
  document.getElementById("btn-print").addEventListener("click", () => {
    window.print();
  });

  // Modal Profile Events
  document.getElementById("btn-new-profile").addEventListener("click", () => {
    openProfileModal();
  });
  document.getElementById("modal-close-btn").addEventListener("click", closeProfileModal);
  document.getElementById("modal-cancel-btn").addEventListener("click", closeProfileModal);
  document.getElementById("modal-profile-form").addEventListener("submit", handleProfileFormSubmit);
}

// Fetch Profiles from Server or Fallback
async function loadProfiles() {
  try {
    const res = await fetch("/api/profiles");
    const json = await res.json();
    if (json.success && json.profiles) {
      state.profiles = json.profiles;
      renderProfilesBar();
      return;
    }
  } catch (err) {
    console.log("Attempting fallback profile loading...");
  }

  try {
    const res2 = await fetch("profiles.json");
    state.profiles = await res2.json();
    renderProfilesBar();
  } catch (e) {
    if (window._DEFAULT_PROFILES) {
      state.profiles = window._DEFAULT_PROFILES;
      renderProfilesBar();
    }
  }
}

function renderProfilesBar() {
  const container = document.getElementById("profiles-container");
  if (!container) return;
  container.innerHTML = "";

  state.profiles.forEach(p => {
    const chip = document.createElement("div");
    chip.className = `profile-chip ${p.id === state.activeProfileId ? "active" : ""}`;
    chip.setAttribute("tabindex", "0");
    chip.setAttribute("role", "button");

    const nameSpan = document.createElement("span");
    nameSpan.className = "chip-name";
    nameSpan.textContent = `${p.name} (${p.city || ""})${p.time_unknown ? " · DOB only" : ""}`;

    const delSpan = document.createElement("span");
    delSpan.className = "chip-delete";
    delSpan.title = "Delete Profile";
    delSpan.innerHTML = "&times;";

    chip.appendChild(nameSpan);
    chip.appendChild(delSpan);

    nameSpan.addEventListener("click", () => {
      selectProfile(p);
    });
    chip.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        selectProfile(p);
      }
    });

    chip.querySelector(".chip-delete").addEventListener("click", (e) => {
      e.stopPropagation();
      deleteProfile(p.id);
    });

    container.appendChild(chip);
  });
}

function selectProfile(p) {
  state.activeProfileId = p.id;
  state.dataEpoch++;
  renderProfilesBar();

  const isUnknown = !!p.time_unknown;
  const unknownBox = document.getElementById("input-time-unknown");
  if (unknownBox) unknownBox.checked = isUnknown;
  syncTimeUnknown(isUnknown, "input-time");

  document.getElementById("input-name").value = p.name;
  document.getElementById("input-date").value = p.date;
  document.getElementById("input-time").value = p.time || "06:35";
  document.getElementById("input-city").value = p.city;
  document.getElementById("input-lat").value = p.latitude;
  document.getElementById("input-lon").value = p.longitude;
  if (p.gender) document.getElementById("input-gender").value = p.gender;
  else document.getElementById("input-gender").value = "Male";
  if (p.timezone !== undefined && p.timezone !== null && p.timezone !== "") {
    document.getElementById("input-tz").value = p.timezone;
  }

  const cached = window._PROFILES_CACHE && window._PROFILES_CACHE[p.id];

  if (isUnknown) {
    if (cached && cached.dob_only) {
      state.dobOnlyData = cached;
      state.dobOnlyMarkdown = (window._DOB_MARKDOWN_CACHE || {})[p.id] || "";
      state.currentData = cached;
      renderAll();
    } else {
      state.dobOnlyData = null;
      state.dobOnlyMarkdown = "";
      state.currentData = null;
      calculateFromForm();
    }
    return;
  }

  state.dobOnlyData = null;
  state.dobOnlyMarkdown = "";
  if (cached && !cached.dob_only) {
    state.currentData = cached;
    renderAll();
  } else {
    state.currentData = null;
    calculateFromForm();
  }
}

async function deleteProfile(id) {
  if (confirm("Are you sure you want to delete this profile?")) {
    try {
      const res = await fetch(`/api/profiles/${id}`, { method: "DELETE" });
      const json = await res.json();
      if (json.success) {
        state.profiles = json.profiles;
        if (state.activeProfileId === id && state.profiles.length > 0) {
          selectProfile(state.profiles[0]);
        } else {
          renderProfilesBar();
        }
        return;
      }
    } catch (err) {
      console.error("Error deleting profile:", err);
    }
    state.profiles = state.profiles.filter(x => x.id !== id);
    if (state.activeProfileId === id && state.profiles.length > 0) {
      selectProfile(state.profiles[0]);
    } else {
      renderProfilesBar();
    }
  }
}

function openProfileModal() {
  document.getElementById("m-id").value = "";
  document.getElementById("m-name").value = "";
  document.getElementById("m-date").value = document.getElementById("input-date").value;
  document.getElementById("m-time").value = document.getElementById("input-time").value || "06:35";
  document.getElementById("m-time-unknown").checked = false;
  syncTimeUnknown(false, "m-time");
  document.getElementById("m-city").value = document.getElementById("input-city").value;
  document.getElementById("m-lat").value = document.getElementById("input-lat").value;
  document.getElementById("m-lon").value = document.getElementById("input-lon").value;
  document.getElementById("m-gender").value = document.getElementById("input-gender").value;
  document.getElementById("m-notes").value = "";
  document.getElementById("modal-profile").classList.remove("hidden");
}

function closeProfileModal() {
  document.getElementById("modal-profile").classList.add("hidden");
}

async function handleProfileFormSubmit(e) {
  e.preventDefault();
  const timeUnknown = document.getElementById("m-time-unknown").checked;
  const profileData = {
    id: document.getElementById("m-id").value || `profile-${Date.now()}`,
    name: document.getElementById("m-name").value,
    date: document.getElementById("m-date").value,
    time: timeUnknown ? "" : document.getElementById("m-time").value,
    time_unknown: timeUnknown,
    city: document.getElementById("m-city").value,
    gender: document.getElementById("m-gender").value || "Male",
    latitude: parseFloat(document.getElementById("m-lat").value),
    longitude: parseFloat(document.getElementById("m-lon").value),
    timezone: parseFloat(document.getElementById("m-tz").value) || 5.5,
    notes: document.getElementById("m-notes").value
  };

  try {
    const res = await fetch("/api/profiles", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(profileData)
    });
    const json = await res.json();
    if (json.success) {
      state.profiles = json.profiles;
      closeProfileModal();
      selectProfile(json.profile);
      return;
    }
  } catch (err) {
    console.log("Falling back to local profile store...");
  }

  // Local fallback
  const idx = state.profiles.findIndex(x => x.id === profileData.id);
  if (idx >= 0) state.profiles[idx] = profileData;
  else state.profiles.push(profileData);
  closeProfileModal();
  selectProfile(profileData);
}

// Fetch Horoscope Data
async function fetchDefaultHoroscope() {
  const epoch = state.dataEpoch;
  try {
    const res = await fetch("/api/calculate/default");
    const json = await res.json();
    if (state.dataEpoch !== epoch) return;
    if (json.success && json.data) {
      state.currentData = json.data;
      if (json.data.dob_only) {
        state.dobOnlyData = json.data;
        state.dobOnlyMarkdown = "";
      } else {
        state.dobOnlyData = null;
        state.dobOnlyMarkdown = "";
      }
      renderAll();
      return;
    }
  } catch (err) {
    console.log("Backend not active, loading from cache...");
  }

  // Check cached JSON
  try {
    const res2 = await fetch("profiles_cache.json");
    if (state.dataEpoch !== epoch) return;
    window._PROFILES_CACHE = await res2.json();
    const cachedDefault = window._PROFILES_CACHE["profile-default"];
    state.currentData = cachedDefault || null;
    if (cachedDefault && cachedDefault.dob_only) {
      state.dobOnlyData = cachedDefault;
      state.dobOnlyMarkdown = (window._DOB_MARKDOWN_CACHE || {})["profile-default"] || "";
    }
    renderAll();
  } catch (e) {
    if (state.dataEpoch !== epoch) return;
    if (window._PROFILES_CACHE) {
      const cachedDefault = window._PROFILES_CACHE["profile-default"];
      state.currentData = cachedDefault || null;
      if (cachedDefault && cachedDefault.dob_only) {
        state.dobOnlyData = cachedDefault;
      }
      renderAll();
    }
  }
}

function syncTimeUnknown(unknown, timeId) {
  const input = document.getElementById(timeId);
  if (!input) return;
  input.disabled = !!unknown;
  input.required = !unknown;
  const group = input.closest(".form-group");
  if (group) group.classList.toggle("time-off", !!unknown);
  const hint = group ? group.querySelector(".time-off-hint") : null;
  if (hint) hint.classList.toggle("hidden", !unknown);
}

async function calculateFromForm() {
  const btn = document.getElementById("btn-calculate");
  const timeUnknown = !!(document.getElementById("input-time-unknown") || {}).checked;
  const epoch = ++state.dataEpoch;
  btn.disabled = true;
  btn.innerHTML = timeUnknown
    ? "<span>⏳ Verifying the whole birth day…</span>"
    : "<span>⏳ Calculating...</span>";

  const payload = {
    name: document.getElementById("input-name").value,
    gender: document.getElementById("input-gender").value,
    city: document.getElementById("input-city").value,
    date: document.getElementById("input-date").value,
    time: document.getElementById("input-time").value,
    latitude: parseFloat(document.getElementById("input-lat").value),
    longitude: parseFloat(document.getElementById("input-lon").value),
    target_year: parseInt(document.getElementById("input-year").value) || 2026,
    tz_offset: parseFloat(document.getElementById("input-tz")?.value || "5.5"),
    time_unknown: timeUnknown
  };

  const optVp = document.getElementById("opt-varshphal");
  if (optVp) optVp.textContent = `Varshphal Chart (Solar Return ${payload.target_year})`;

  const endpoint = timeUnknown ? "/api/calculate/dob-only" : "/api/calculate";

  try {
    const res = await fetch(endpoint, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload)
    });
    const json = await res.json();
    if (epoch !== state.dataEpoch) return;
    if (json.success && json.data) {
      if (timeUnknown) {
        state.dobOnlyData = json.data;
        state.dobOnlyMarkdown = json.markdown || "";
      } else {
        state.dobOnlyData = null;
        state.dobOnlyMarkdown = "";
      }
      state.currentData = json.data;
      renderAll();
      if (timeUnknown) {
        const panel = document.getElementById("dob-only-panel");
        if (panel) panel.scrollIntoView({ behavior: "smooth", block: "start" });
      }
      btn.disabled = false;
      btn.innerHTML = "<span>✨ Calculate Kundali</span>";
      return;
    } else {
      alert("Calculation error: " + (json.error || "Unknown error"));
    }
  } catch (err) {
    // If backend isn't running, alert the user to run run.bat
    alert("Backend calculation server not detected. Please double-click 'run.bat' to launch the full calculation server, or switch among the 6 pre-loaded history profiles above!");
  } finally {
    if (epoch === state.dataEpoch) {
      btn.disabled = false;
      btn.innerHTML = "<span>✨ Calculate Kundali</span>";
    }
  }
}

// Render All Modules
function renderAll() {
  if (!state.currentData) return;
  const panel = document.getElementById("dob-only-panel");
  const report = document.querySelector(".report");
  const nav = document.getElementById("section-nav");
  const styleRow = document.querySelector(".hero-style-row");

  if (state.currentData.dob_only) {
    if (panel) panel.classList.remove("hidden");
    if (report) report.classList.add("hidden");
    if (nav) nav.classList.add("hidden");
    if (styleRow) styleRow.classList.add("hidden");
    renderDobOnlyPanel();
    renderDobOnlyHero();
    return;
  }

  if (panel) panel.classList.add("hidden");
  if (report) report.classList.remove("hidden");
  if (nav) nav.classList.remove("hidden");
  if (styleRow) styleRow.classList.remove("hidden");

  renderCharts();
  renderHeroChart();
  renderPanchanga();
  renderAvkahadaAndGhatak();
  renderPlanetaryAndChalitTables();
  renderShadbalaAndBhavabala();
  renderAshtakvarga();
  renderAspects();
  renderDashas();
  renderJaiminiAndFriendship();
  renderKPSystem();
  renderLalKitabAndSadeSati();
  renderExtendedModules();
}

// ---------- DOB-only verified panel ----------
function dobEsc(v) {
  return String(v == null ? "" : v)
    .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function dobValue(v, fallback) {
  return (v === null || v === undefined || v === "") ? (fallback || "—") : v;
}

function dobFixedChartPlanets(data) {
  return (data.planets || [])
    .filter(p => p.sign_fixed && p.sign !== null && p.sign !== undefined)
    .map(p => ({
      name: p.name,
      sign: p.sign,
      deg: (p.degree_min === null || p.degree_min === undefined) ? "" : `${Math.floor(p.degree_min % 30)}°`,
      is_retro: p.is_retrograde === true,
      is_combust: p.is_combust === true
    }));
}

function renderDobOnlyHero() {
  const d = state.dobOnlyData;
  if (!d) return;
  const box = document.getElementById("svg-hero-container");
  if (box) box.innerHTML = createSouthIndianSVG(dobFixedChartPlanets(d), -1, "D1");
  const b = d.birth_details || {};
  const hl = document.getElementById("hero-lagna");
  if (hl) hl.textContent = "Not available";
  const moon = (d.planets || []).find(p => p.name === "Moon") || {};
  const hm = document.getElementById("hero-moon");
  if (hm) {
    hm.textContent = [moon.sign_name, moon.nak_name].filter(Boolean).join(" • ")
      || "Moon changes during the day";
  }
}

function renderDobOnlyPanel() {
  const d = state.dobOnlyData;
  const panel = document.getElementById("dob-only-panel");
  if (!d || !panel) return;

  const b = d.birth_details || {};
  const acc = d.accuracy || {};
  const astro = d.astronomy || {};
  const planets = d.planets || [];
  const sun = planets.find(p => p.name === "Sun") || {};
  const moon = planets.find(p => p.name === "Moon") || {};
  const name = document.getElementById("input-name").value || "—";
  const city = document.getElementById("input-city").value || "—";
  const gender = document.getElementById("input-gender").value || "—";

  const signText = p => p.sign_name ? dobEsc(p.sign_name) : `<span class="dob-warn">Changes during the day</span>`;
  const flagText = (val, yes, no) => val === true ? yes : (val === false ? no : `<span class="dob-warn">changes</span>`);

  const bigCard = (title, p) => `
    <div class="dob-card">
      <div class="dob-card-title">${dobEsc(title)}</div>
      <div class="dob-card-sign">${signText(p)}</div>
      <div class="dob-card-rows">
        <div><span>Nakshatra</span><b>${p.nak_name ? dobEsc(p.nak_name) : "changes"}</b></div>
        <div><span>Pada</span><b>${p.pada_fixed ? ("Pada " + dobEsc(p.pada)) : "changes"}</b></div>
        <div><span>Degree range</span><b>${p.degree_range ? dobEsc(p.degree_range) : "changes sign"}</b></div>
        <div><span>Lord</span><b>${p.sign_lord ? dobEsc(p.sign_lord) : "changes"}</b></div>
      </div>
    </div>`;

  const planetRows = planets.map(p => {
    const combustion = ["Sun", "Rahu", "Ketu"].includes(p.name)
      ? "—"
      : flagText(p.is_combust, "Combust", "Not combust");
    return `
    <tr>
      <td class="dob-planet-name">${dobEsc(p.name)}</td>
      <td>${signText(p)}</td>
      <td>${p.degree_range ? dobEsc(p.degree_range) : "—"}</td>
      <td>${p.nak_name ? dobEsc(p.nak_name) : "—"}</td>
      <td>${p.pada_fixed ? dobEsc(p.pada) : "—"}</td>
      <td>${flagText(p.is_retrograde, "Retrograde", "Direct")}</td>
      <td>${combustion}</td>
      <td>${p.d9_sign_name ? dobEsc(p.d9_sign_name) : "—"}</td>
    </tr>`;
  }).join("");

  const ps = d.panchanga_at_sunrise;
  const psHtml = ps ? `
    <div class="dob-card dob-panchanga">
      <div class="dob-card-title">Panchanga at sunrise</div>
      <p class="dob-note">This is the panchanga of the <b>day at sunrise</b> — not your birth panchanga.</p>
      <div class="dob-card-rows">
        <div><span>Sunrise</span><b>${dobEsc(ps.time)}</b></div>
        <div><span>Tithi</span><b>${dobEsc((ps.tithi || {}).name)}</b></div>
        <div><span>Yoga</span><b>${dobEsc((ps.yoga || {}).name)}</b></div>
        <div><span>Karana</span><b>${dobEsc((ps.karana || {}).name)}</b></div>
        <div><span>Vara</span><b>${dobEsc((ps.vara || {}).name)}</b></div>
      </div>
    </div>` : "";

  const ayan = astro.lahiri_true_ayanamsa || {};
  const astroHtml = `
    <div class="dob-card dob-astro">
      <div class="dob-card-title">Sun &amp; day</div>
      <div class="dob-card-rows">
        <div><span>Sunrise</span><b>${dobEsc(astro.sunrise || "—")}</b></div>
        <div><span>Sunset</span><b>${dobEsc(astro.sunset || "—")}</b></div>
        <div><span>Day length</span><b>${dobEsc(astro.day_duration || "—")}</b></div>
        <div><span>Lahiri ayanamsa</span><b>${dobEsc(ayan.range || "—")}</b></div>
      </div>
    </div>`;

  const changeBlocks = [];
  const renderSegments = seg => {
    const rows = (seg.segments || []).map(s =>
      `<tr><td>${dobEsc(s.start)}</td><td>${dobEsc(s.end)}</td><td>${dobEsc(s.value)}</td></tr>`).join("");
    return `
      <div class="dob-change-block">
        <div class="dob-change-title">${dobEsc(seg.label)}</div>
        <table class="dob-change-table">
          <thead><tr><th>From</th><th>To</th><th>Value</th></tr></thead>
          <tbody>${rows}</tbody>
        </table>
      </div>`;
  };
  (d.changes || []).forEach(s => changeBlocks.push(renderSegments(s)));
  (d.panchanga_changes || []).forEach(s => changeBlocks.push(renderSegments(s)));

  const unavailable = (d.unavailable || []).map(u =>
    `<li><b>${dobEsc(u.item)}</b><span>${dobEsc(u.reason)}</span></li>`).join("");

  panel.innerHTML = `
    <div class="dob-head">
      <div class="dob-head-main">
        <span class="dob-badge">✓ Verified — no birth time needed</span>
        <h2>${dobEsc(name)}</h2>
        <p class="dob-meta">${dobEsc(b.date_display || b.date || "—")} &middot; ${dobEsc(city)} &middot; ${dobEsc(gender)}</p>
      </div>
      <div class="dob-proof">
        <div class="dob-proof-line"><b>${dobEsc(acc.samples)}</b> instants checked</div>
        <div class="dob-proof-line">Every ${dobEsc(acc.step_seconds)} s &middot; boundaries solved to ${dobEsc(acc.change_resolution_seconds)} s</div>
        <div class="dob-proof-line">${dobEsc(acc.ephemeris || "Swiss Ephemeris DE431")}</div>
        <div class="dob-proof-line dob-proof-rule">Shown only if identical at every instant and clear of the nearest boundary.</div>
      </div>
    </div>

    <div class="dob-grid">
      ${bigCard("Sun", sun)}
      ${bigCard("Moon", moon)}
      <div class="dob-card dob-chart-card">
        <div class="dob-card-title">Rashi chart (fixed signs only)</div>
        <div class="dob-chart-svg">${createSouthIndianSVG(dobFixedChartPlanets(d), -1, "D1")}</div>
        <p class="dob-note">Lagna is not drawn: the ascendant needs the birth time. Planets that change sign during the day are listed below instead of being placed.</p>
      </div>
    </div>

    <h3 class="dob-title">Provably fixed planetary values</h3>
    <div class="dob-table-wrap">
      <table class="dob-table">
        <thead><tr><th>Planet</th><th>Rashi</th><th>Degree range</th><th>Nakshatra</th><th>Pada</th><th>Motion</th><th>Combustion</th><th>D9</th></tr></thead>
        <tbody>${planetRows}</tbody>
      </table>
    </div>

    <div class="dob-grid dob-grid-2">
      ${psHtml}
      ${astroHtml}
    </div>

    <details class="dob-details" ${changeBlocks.length ? "" : "hidden"}>
      <summary>Values that change during the birth day (${changeBlocks.length})</summary>
      <p class="dob-note">These switch while you could have been born. They are shown as day events only, never as your birth value.</p>
      ${changeBlocks.join("")}
    </details>

    <details class="dob-details">
      <summary>Not shown — needs the birth time (${(d.unavailable || []).length})</summary>
      <ul class="dob-unavailable">${unavailable}</ul>
    </details>

    <p class="dob-footer-note">Why this is safe: a value appears above only when the full-day scan proves it never changed, and the nearest sign / nakshatra / pada boundary is farther away than the planet could travel between samples. If there was any doubt, it was left out.</p>
  `;
}

// RENDER CHARTS (North & South Indian SVG)
function renderCharts() {
  const data = state.currentData;
  if (!data || data.dob_only) return;

  const chartKey = state.selectedChart;
  const chartPlanets = getPlanetsForChart(chartKey);
  const lagnaSign = getLagnaForChart(chartKey);

  // Render Primary Chart
  const svgPrimary = state.chartStyle === "north" 
    ? createNorthIndianSVG(chartPlanets, lagnaSign, chartKey)
    : createSouthIndianSVG(chartPlanets, lagnaSign, chartKey);
  document.getElementById("svg-chart-container").innerHTML = svgPrimary;

  // Render Companion D9 Navamsha
  const d9Planets = getPlanetsForChart("D9");
  const d9Lagna = getLagnaForChart("D9");
  const svgD9 = state.chartStyle === "north"
    ? createNorthIndianSVG(d9Planets, d9Lagna, "D9")
    : createSouthIndianSVG(d9Planets, d9Lagna, "D9");
  document.getElementById("svg-d9-container").innerHTML = svgD9;

  // Update Lagna Badge
  document.getElementById("badge-asc-info").textContent = `Lagna: ${ZODIAC_NAMES[lagnaSign]} (${lagnaSign + 1})`;

  // Render Planet Ribbon
  renderPlanetRibbon();
}

function setChartStyle(style) {
  if (style !== "north" && style !== "south") return;
  state.chartStyle = style;
  document.querySelectorAll("[data-style]").forEach(p => {
    p.classList.toggle("active", p.getAttribute("data-style") === style);
  });
  const tag = document.getElementById("current-style-tag");
  if (tag) tag.textContent = style === "north" ? "North Indian Diamond" : "South Indian Square";
  renderCharts();
  renderHeroChart();
}

function renderHeroChart() {
  const data = state.currentData;
  if (!data) return;
  if (data.dob_only) { renderDobOnlyHero(); return; }
  const box = document.getElementById("svg-hero-container");
  if (box) {
    const planets = getPlanetsForChart("D1");
    const lagna = getLagnaForChart("D1");
    box.innerHTML = createNorthIndianSVG(planets, lagna, "D1");
  }
  const b = data.birth_details || {};
  const hl = document.getElementById("hero-lagna");
  if (hl) hl.textContent = b.lagna_sign || "–";
  const hm = document.getElementById("hero-moon");
  if (hm) hm.textContent = [b.rasi_name, b.moon_nakshatra].filter(Boolean).join(" • ") || "–";
}

function norm360(lon) { return ((lon % 360) + 360) % 360; }
function signOf(lon) { return Math.floor(norm360(lon) / 30) % 12; }

function getPlanetsForChart(chartKey) {
  const data = state.currentData;
  const res = [];

  if (chartKey === "Chalit") {
    data.planets_summary.forEach(p => {
      res.push({
        name: p.name,
        house: p.house,
        sign: signOf(p.degree_val),
        deg: p.degree_str,
        is_retro: p.is_retrograde,
        is_combust: p.is_combust
      });
    });
    return res;
  }

  if (chartKey === "Varshphal") {
    const vp = data.varshphal;
    const vpLagnaSign = signOf(vp.varshphal_lagna);
    Object.keys(vp.planets).forEach(pName => {
      const p = vp.planets[pName];
      const pSign = signOf(p.sidereal);
      const house = ((pSign - vpLagnaSign + 12) % 12) + 1;
      res.push({
        name: pName,
        house: house,
        sign: pSign,
        deg: `${Math.floor(p.sidereal % 30)}°`,
        is_retro: p.is_retrograde,
        is_combust: p.is_combust
      });
    });
    return res;
  }

  if (chartKey === "Karakamsa" || chartKey === "Swamsa") {
    // Karakamsa and Swamsa are the same Jaimini chart (Atmakaraka Navamsha as
    // Lagna); both options are kept as synonyms. Retrograde is instant-global
    // so it is carried; combustion is D1-longitude-defined (see D-vargas note).
    const akSign = data.jaimini.karakamsa_sign;
    const d9Map = data.shodashvargas;
    ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"].forEach(p => {
      const pD9Sign = d9Map[p]["D9"];
      const house = ((pD9Sign - akSign + 12) % 12) + 1;
      const orig = data.planets_summary.find(x => x.name === p);
      res.push({
        name: p,
        house: house,
        sign: pD9Sign,
        deg: "",
        is_retro: orig ? orig.is_retrograde : false,
        is_combust: orig ? orig.is_combust : false
      });
    });
    return res;
  }

  if (chartKey === "Ashtakvarga") {
    const sav = data.ashtakvarga.sav;
    const lagnaSign = signOf(data.birth_details.lagna_degree);
    for (let h = 1; h <= 12; h++) {
      const sign = (lagnaSign + h - 1) % 12;
      res.push({
        name: `SAV:${sav[sign]}`,
        house: h,
        sign: sign,
        deg: "",
        is_retro: false,
        is_combust: false
      });
    }
    return res;
  }

  // Standard divisional chart (D1, D2, ..., D60)
  // NOTE: R (retrograde, instant speed) carries into vargas; C (combust) is
  // D1-longitude-defined and shown for reference at the same instant.
  const vKey = chartKey.startsWith("D") ? chartKey : "D1";
  const lagnaSign = data.shodashvargas["Lagna"][vKey];

  ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"].forEach(p => {
    const pSign = data.shodashvargas[p][vKey];
    const house = ((pSign - lagnaSign + 12) % 12) + 1;
    const orig = data.planets_summary.find(x => x.name === p);
    res.push({
      name: p,
      house: house,
      sign: pSign,
      deg: orig ? `${Math.floor(orig.degree_val % 30)}°` : "",
      is_retro: orig ? orig.is_retrograde : false,
      is_combust: orig ? orig.is_combust : false
    });
  });

  return res;
}

function getLagnaForChart(chartKey) {
  const data = state.currentData;
  if (chartKey === "Varshphal") {
    return signOf(data.varshphal.varshphal_lagna);
  }
  if (chartKey === "Karakamsa" || chartKey === "Swamsa") {
    return data.jaimini.karakamsa_sign;
  }
  const vKey = chartKey.startsWith("D") ? chartKey : "D1";
  return data.shodashvargas["Lagna"][vKey];
}

// North Indian Diamond SVG Generator
function createNorthIndianSVG(planets, lagnaSign, title) {
  const housePlanets = {};
  for (let h = 1; h <= 12; h++) housePlanets[h] = [];
  planets.forEach(p => {
    if (housePlanets[p.house]) housePlanets[p.house].push(p);
  });

  const houseCoords = {
    1: { cx: 250, cy: 125, sx: 250, sy: 75 },
    2: { cx: 125, cy: 62, sx: 160, sy: 40 },
    3: { cx: 62, cy: 125, sx: 40, sy: 160 },
    4: { cx: 125, cy: 250, sx: 75, sy: 250 },
    5: { cx: 62, cy: 375, sx: 40, sy: 340 },
    6: { cx: 125, cy: 438, sx: 160, sy: 460 },
    7: { cx: 250, cy: 375, sx: 250, sy: 425 },
    8: { cx: 375, cy: 438, sx: 340, sy: 460 },
    9: { cx: 438, cy: 375, sx: 460, sy: 340 },
    10: { cx: 375, cy: 250, sx: 425, sy: 250 },
    11: { cx: 438, cy: 125, sx: 460, sy: 160 },
    12: { cx: 375, cy: 62, sx: 340, sy: 40 }
  };

  let planetsSVG = "";
  for (let h = 1; h <= 12; h++) {
    const signNum = ((lagnaSign + h - 1) % 12) + 1;
    const c = houseCoords[h];

    // Sign number badge (house 1 carries the ASC marker, matching South view)
    const ascMark = (h === 1) ? " ASC" : "";
    planetsSVG += `<text x="${c.sx}" y="${c.sy}" class="svg-sign-num" text-anchor="middle">${signNum}${ascMark}</text>`;

    // Planet labels in this house
    const pList = housePlanets[h];
    const totalP = pList.length;
    pList.forEach((p, idx) => {
      const yOffset = (idx - (totalP - 1) / 2) * 14;
      let pShort = p.name.substring(0, 2);
      if (p.name.startsWith("SAV")) pShort = p.name;
      let attr = "";
      if (p.is_retro) attr += " R";
      if (p.is_combust) attr += " C";

      const text = `${pShort} ${p.deg}${attr}`.trim();
      planetsSVG += `<text x="${c.cx}" y="${c.cy + yOffset}" class="svg-planet-text" text-anchor="middle">${text}</text>`;
    });
  }

  const gradId = "goldGrad_" + String(title || "chart").replace(/[^a-zA-Z0-9]/g, "_");
  return `
    <svg viewBox="0 0 500 500" class="kundali-svg">
      <defs>
        <linearGradient id="${gradId}" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#f7d58b"/>
          <stop offset="100%" stop-color="#b8860b"/>
        </linearGradient>
      </defs>
      <style>
        .svg-bg { fill: #0b101c; }
        .svg-line { stroke: #dfb15b; stroke-width: 1.6; stroke-linecap: round; }
        .svg-sign-num { fill: #94a3b8; font-size: 11px; font-weight: 600; font-family: Inter, sans-serif; }
        .svg-planet-text { fill: #f8fafc; font-size: 11px; font-weight: 700; font-family: Inter, sans-serif; filter: drop-shadow(0 1px 2px rgba(0,0,0,0.8)); }
      </style>
      <rect x="0" y="0" width="500" height="500" class="svg-bg" rx="10"/>
      <rect x="10" y="10" width="480" height="480" fill="none" stroke="#dfb15b" stroke-width="2.5" rx="6"/>
      <line x1="10" y1="10" x2="490" y2="490" class="svg-line"/>
      <line x1="490" y1="10" x2="10" y2="490" class="svg-line"/>
      <line x1="250" y1="10" x2="490" y2="250" class="svg-line"/>
      <line x1="490" y1="250" x2="250" y2="490" class="svg-line"/>
      <line x1="250" y1="490" x2="10" y2="250" class="svg-line"/>
      <line x1="10" y1="250" x2="250" y2="10" class="svg-line"/>
      ${planetsSVG}
    </svg>
  `;
}

// South Indian Square Grid SVG Generator
// NOTE: for Chalit (Bhava) charts, planets are grouped by Bhava (house)
// mapped onto Lagna-relative boxes, matching the North chart's Bhava view.
function createSouthIndianSVG(planets, lagnaSign, title) {
  const signBoxes = {
    11: { x: 10, y: 10 },   // Pisces
    0:  { x: 130, y: 10 },  // Aries
    1:  { x: 250, y: 10 },  // Taurus
    2:  { x: 370, y: 10 },  // Gemini
    3:  { x: 370, y: 130 }, // Cancer
    4:  { x: 370, y: 250 }, // Leo
    5:  { x: 370, y: 370 }, // Virgo
    6:  { x: 250, y: 370 }, // Libra
    7:  { x: 130, y: 370 }, // Scorpio
    8:  { x: 10, y: 370 },  // Sagittarius
    9:  { x: 10, y: 250 },  // Capricorn
    10: { x: 10, y: 130 }   // Aquarius
  };

  const signPlanets = {};
  for (let s = 0; s < 12; s++) signPlanets[s] = [];
  const isChalitBhava = (title === "Chalit");
  planets.forEach(p => {
    const box = isChalitBhava ? ((lagnaSign + (p.house || 1) - 1) % 12) : p.sign;
    if (signPlanets[box] !== undefined) signPlanets[box].push(p);
  });

  let contentSVG = "";
  for (let s = 0; s < 12; s++) {
    const box = signBoxes[s];
    const isLagna = (s === lagnaSign);

    contentSVG += `<text x="${box.x + 8}" y="${box.y + 16}" class="svg-sign-south">${ZODIAC_NAMES[s].substring(0,3)}</text>`;
    if (isLagna) {
      contentSVG += `<text x="${box.x + 105}" y="${box.y + 16}" class="svg-asc-badge" text-anchor="end">ASC</text>`;
    }

    const pList = signPlanets[s];
    pList.forEach((p, idx) => {
      const y = box.y + 36 + idx * 14;
      let pShort = p.name;
      if (p.name.startsWith("SAV")) pShort = p.name;
      else pShort = p.name.substring(0, 2);
      let text = `${pShort} ${p.deg}`.trim();
      if (p.is_retro) text += " (R)";
      if (p.is_combust) text += " (C)";
      contentSVG += `<text x="${box.x + 12}" y="${y}" class="svg-planet-text">${text}</text>`;
    });
  }

  return `
    <svg viewBox="0 0 500 500" class="kundali-svg">
      <style>
        .svg-bg { fill: #0b101c; }
        .svg-grid-line { stroke: #dfb15b; stroke-width: 1.8; }
        .svg-sign-south { fill: #94a3b8; font-size: 11px; font-weight: bold; font-family: Inter, sans-serif; }
        .svg-asc-badge { fill: #e6b85c; font-size: 11px; font-weight: bold; font-family: Inter, sans-serif; }
        .svg-planet-text { fill: #f8fafc; font-size: 11px; font-weight: 700; font-family: Inter, sans-serif; }
        .svg-center-title { fill: #e6b85c; font-size: 18px; font-weight: bold; font-family: Cinzel, serif; }
      </style>
      <rect x="0" y="0" width="500" height="500" class="svg-bg" rx="10"/>
      <rect x="10" y="10" width="480" height="480" fill="none" stroke="#dfb15b" stroke-width="2.5" rx="6"/>
      <line x1="130" y1="10" x2="130" y2="490" class="svg-grid-line"/>
      <line x1="250" y1="10" x2="250" y2="130" class="svg-grid-line"/>
      <line x1="250" y1="370" x2="250" y2="490" class="svg-grid-line"/>
      <line x1="370" y1="10" x2="370" y2="490" class="svg-grid-line"/>
      <line x1="10" y1="130" x2="490" y2="130" class="svg-grid-line"/>
      <line x1="10" y1="250" x2="130" y2="250" class="svg-grid-line"/>
      <line x1="370" y1="250" x2="490" y2="250" class="svg-grid-line"/>
      <line x1="10" y1="370" x2="490" y2="370" class="svg-grid-line"/>
      <rect x="130" y="130" width="240" height="240" fill="#070a14"/>
      <text x="250" y="245" class="svg-center-title" text-anchor="middle">${title}</text>
      <text x="250" y="270" fill="#94a3b8" font-size="12px" text-anchor="middle">South Indian Grid</text>
      ${contentSVG}
    </svg>
  `;
}

function renderPlanetRibbon() {
  const container = document.getElementById("planets-ribbon-container");
  if (!container) return;
  container.innerHTML = "";
  state.currentData.planets_summary.forEach(p => {
    const chip = document.createElement("div");
    chip.className = "ribbon-chip";
    chip.innerHTML = `
      <span class="p-name">${p.name} ${p.is_retrograde ? "(R)" : ""}${p.is_combust ? " (C)" : ""}</span>
      <span class="p-sign">${p.sign.split(" ")[0]}</span>
      <span class="p-deg">${p.degree_str} (H${p.house})</span>
    `;
    container.appendChild(chip);
  });
}

// RENDER PANCHANGA & BIRTH
function renderPanchanga() {
  const d = state.currentData;
  const p = d.panchanga;
  const b = d.birth_details;

  document.getElementById("p-tithi-name").textContent = p.tithi.name;
  document.getElementById("p-tithi-sub").textContent = `${p.tithi.paksha} (${p.tithi.pct}% elapsed)`;
  document.getElementById("p-paksha").textContent = p.tithi.paksha;
  document.getElementById("p-nakshatra").textContent = b.moon_nakshatra;
  document.getElementById("p-nak-lord").textContent = `Lord: ${b.moon_nak_lord}`;
  document.getElementById("p-yoga").textContent = p.yoga.name;
  document.getElementById("p-yoga-sub").textContent = `Yoga #${p.yoga.index} (${p.yoga.pct}%)`;
  document.getElementById("p-karana").textContent = p.karana.name;
  document.getElementById("p-vara").textContent = p.vara.name;
  document.getElementById("p-vara-lord").textContent = `Day Lord: ${p.vara.lord}`;

  document.getElementById("p-ishtkaal").textContent = p.ishtkaal;
  document.getElementById("p-lmt").textContent = p.lmt;
  document.getElementById("p-gmt").textContent = p.gmt;
  document.getElementById("p-time-corr").textContent = p.local_time_corr;
  document.getElementById("p-war-corr").textContent = p.war_time_corr;
  document.getElementById("p-sunrise").textContent = p.sunrise;
  document.getElementById("p-sunset").textContent = p.sunset;
  document.getElementById("p-day-dur").textContent = p.day_duration;
  document.getElementById("p-night-dur").textContent = p.night_duration;

  document.getElementById("p-jd").textContent = b.julian_day;
  document.getElementById("p-sid").textContent = `${b.sidereal_time}°`;
  document.getElementById("p-obliq").textContent = `${b.obliquity}°`;
  document.getElementById("p-lahiri").textContent = `${b.ayanamsa_lahiri}°`;
  document.getElementById("p-kp-ayan").textContent = `${b.ayanamsa_kp}°`;
  document.getElementById("p-sun-ind").textContent = b.sun_sign_indian;
  document.getElementById("p-sun-west").textContent = b.sun_sign_western;
  document.getElementById("p-lagna-lord").textContent = b.lagna_lord;
  document.getElementById("p-rasi-lord").textContent = b.rasi_lord;
}

// RENDER AVKAHADA & GHATAK
function renderAvkahadaAndGhatak() {
  const d = state.currentData;
  const a = d.avkahada;
  const g = d.ghatak;

  document.getElementById("avk-varna").textContent = a.varna;
  document.getElementById("avk-vashya").textContent = a.vashya;
  document.getElementById("avk-yoni").textContent = a.yoni;
  document.getElementById("avk-gana").textContent = a.gana;
  document.getElementById("avk-nadi").textContent = a.nadi;
  document.getElementById("avk-tatva").textContent = a.tatva;
  document.getElementById("avk-paya").textContent = a.paya;
  document.getElementById("avk-varna-lord").textContent = a.varna_lord;

  document.getElementById("gh-day").textContent = g.bad_day;
  document.getElementById("gh-month").textContent = g.bad_month || "-";
  document.getElementById("gh-tithi").textContent = g.bad_tithi;
  document.getElementById("gh-nak").textContent = g.bad_nak;
  document.getElementById("gh-prahar").textContent = g.bad_prahar;
  document.getElementById("gh-rasi").textContent = g.bad_rasi;
  document.getElementById("gh-lagna").textContent = g.bad_lagna;
  document.getElementById("gh-yoga").textContent = g.bad_yoga;
  document.getElementById("gh-karan").textContent = g.bad_karan;
  document.getElementById("gh-planets").textContent = g.bad_planets;
}

// RENDER PLANETARY & CHALIT TABLES
function renderPlanetaryAndChalitTables() {
  const d = state.currentData;

  const tbodyP = document.getElementById("tbody-planets");
  tbodyP.innerHTML = "";
  d.planets_summary.forEach(p => {
    const tr = document.createElement("tr");
    let status = [];
    if (p.is_retrograde) status.push("<span class='val-danger'>Retrograde (R)</span>");
    if (p.is_combust) status.push("<span class='val-danger'>Combust (C)</span>");
    if (status.length === 0) status.push("Direct");

    tr.innerHTML = `
      <td class="val-bold">${p.name}</td>
      <td>${p.sign}</td>
      <td>${p.degree_str}</td>
      <td class="val-bold">House ${p.house}</td>
      <td>${p.latitude}°</td>
      <td>${p.speed > 0 ? "+" : ""}${p.speed}</td>
      <td>${status.join(", ")}</td>
      <td>${p.nakshatra}</td>
      <td>${p.pada}</td>
      <td>${p.nak_lord}</td>
    `;
    tbodyP.appendChild(tr);
  });

  const tbodyC = document.getElementById("tbody-chalit");
  tbodyC.innerHTML = "";
  d.chalit_cusps.forEach(c => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">Bhava ${c.house}</td>
      <td>${c.sign}</td>
      <td>${c.begin_str}</td>
      <td class="val-bold text-accent">${c.mid_str}</td>
      <td>${c.end_str}</td>
    `;
    tbodyC.appendChild(tr);
  });
}

// RENDER SHADBALA & BHAVABALA
function renderShadbalaAndBhavabala() {
  const d = state.currentData;

  const tbodyS = document.getElementById("tbody-shadbala");
  tbodyS.innerHTML = "";
  const sKeys = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];
  sKeys.forEach(p => {
    const row = d.shadbala[p];
    if (!row) return;
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${p}</td>
      <td>${row.ochcha_bala}</td>
      <td>${row.saptavargaja_bala}</td>
      <td>${row.ojayugma_bala}</td>
      <td>${row.kendra_bala}</td>
      <td class="val-bold">${row.sthana_bala}</td>
      <td>${row.dig_bala}</td>
      <td>${row.kala_bala}</td>
      <td>${row.chesta_bala}</td>
      <td>${row.naisargika_bala}</td>
      <td>${row.drik_bala}</td>
      <td class="val-bold">${row.total_virupas}</td>
      <td class="val-bold text-accent">${row.total_rupas}</td>
      <td>${row.min_requirement}</td>
      <td class="${row.ratio >= 1.0 ? 'val-bold' : 'val-danger'}">${row.ratio}</td>
      <td class="val-bold">#${row.relative_rank}</td>
    `;
    tbodyS.appendChild(tr);
  });

  const tbodyB = document.getElementById("tbody-bhavabala");
  tbodyB.innerHTML = "";
  d.bhavabala.forEach(b => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">House ${b.house}</td>
      <td>${b.sign}</td>
      <td>${b.lord}</td>
      <td>${b.bhavadhipati_bala}</td>
      <td>${b.bhavdig_bala}</td>
      <td>${b.bhavdrishti_bala}</td>
      <td class="val-bold">${b.total_virupas}</td>
      <td class="val-bold text-accent">${b.total_rupas}</td>
      <td class="val-bold">#${b.relative_rank}</td>
    `;
    tbodyB.appendChild(tr);
  });
}

// RENDER ASHTAKVARGA
function renderAshtakvarga() {
  const d = state.currentData;
  const av = d.ashtakvarga;

  const tbody = document.getElementById("tbody-ashtakvarga");
  tbody.innerHTML = "";
  const planets = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];

  planets.forEach(p => {
    const row = av.bav[p];
    const tr = document.createElement("tr");
    const total = row.reduce((a, b) => a + b, 0);
    tr.innerHTML = `
      <td class="val-bold">${p}</td>
      ${row.map(val => `<td>${val}</td>`).join("")}
      <td class="val-bold">${total}</td>
    `;
    tbody.appendChild(tr);
  });

  const trSAV = document.createElement("tr");
  const savTotal = av.sav.reduce((a, b) => a + b, 0);
  trSAV.style.background = "rgba(230, 184, 92, 0.15)";
  trSAV.innerHTML = `
    <td class="val-bold text-accent">SAV Total</td>
    ${av.sav.map(val => `<td class="val-bold text-accent">${val}</td>`).join("")}
    <td class="val-bold text-accent">${savTotal}</td>
  `;
  tbody.appendChild(trSAV);

  renderPrastharaTable();
}

function renderPrastharaTable() {
  const d = state.currentData;
  const planet = state.selectedPrastharaPlanet;
  const grid = d.ashtakvarga.prasthara[planet];
  const tbody = document.getElementById("tbody-prasthara");
  tbody.innerHTML = "";

  if (!grid) return;

  grid.forEach(r => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${r.donor}</td>
      ${r.row.map(v => `<td>${v === 1 ? '<span style="color:#e6b85c;font-weight:bold;">1</span>' : '0'}</td>`).join("")}
      <td class="val-bold">${r.total}</td>
    `;
    tbody.appendChild(tr);
  });
}

// RENDER ASPECTS
function renderAspects() {
  const d = state.currentData;
  const asp = d.aspects;

  const tbodyP = document.getElementById("tbody-planetary-aspects");
  tbodyP.innerHTML = "";
  const vedicRows = (asp.vedic_aspects || []).map(a => ({...a, nature: "Vedic"}));
  [...vedicRows, ...asp.planetary_aspects].forEach(a => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${a.planet1}</td>
      <td class="val-bold">${a.planet2}</td>
      <td>${a.aspect}</td>
      <td class="text-accent" style="font-size:1.1rem;">${a.symbol}</td>
      <td>${a.angle}°</td>
      <td>${a.actual_diff}°</td>
      <td>${a.orb}°</td>
      <td><span class="badge badge-accent">${a.weight}%</span></td>
      <td>${a.nature}</td>
    `;
    tbodyP.appendChild(tr);
  });

  const tbodyC = document.getElementById("tbody-chalit-aspects");
  tbodyC.innerHTML = "";
  asp.chalit_aspects.forEach(a => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">House ${a.house}</td>
      <td>${a.planet}</td>
      <td>${a.symbol} ${a.aspect}</td>
      <td>${a.orb}°</td>
      <td>${a.weight}%</td>
    `;
    tbodyC.appendChild(tr);
  });

  const tbodyKP = document.getElementById("tbody-kp-aspects");
  tbodyKP.innerHTML = "";
  asp.kp_aspects.forEach(a => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">Cusp ${a.cusp}</td>
      <td>${a.planet}</td>
      <td>${a.symbol} ${a.aspect}</td>
      <td>${a.orb}°</td>
      <td>${a.weight}%</td>
    `;
    tbodyKP.appendChild(tr);
  });
}

// RENDER DASHAS
function renderDashas() {
  const d = state.currentData;

  document.getElementById("dasa-balance-text").textContent = d.vimshottari.balance;

  const container = document.getElementById("vimshottari-tree-container");
  container.innerHTML = "";

  d.vimshottari.mahadashas.forEach((m, idx) => {
    const mDiv = document.createElement("div");
    mDiv.className = "dasha-m-row";

    const header = document.createElement("div");
    header.className = "dasha-m-header";
    header.innerHTML = `
      <span><strong>${m.lord} Mahadasha</strong> (${m.total_years || m.years} Yrs${m.is_balance ? `, ${m.years} remaining` : ""})</span>
      <span>${m.start} &rarr; ${m.end} <span style="font-size:0.75rem;margin-left:8px;">▼</span></span>
    `;

    const subContent = document.createElement("div");
    subContent.className = "dasha-m-sub";
    subContent.style.display = idx === 0 ? "block" : "none";

    const subGrid = document.createElement("div");
    subGrid.className = "sub-dasha-grid";

    m.antardashas.forEach(a => {
      const card = document.createElement("div");
      card.className = "sub-dasha-card";
      const hasPD = a.pratyantardashas && a.pratyantardashas.length > 0;
      card.style.cursor = hasPD ? "pointer" : "default";
      card.innerHTML = `
        <div class="sd-lord">${m.lord} - ${a.lord} ${hasPD ? '<span style="font-size:0.7rem;opacity:0.7;margin-left:4px;">▼</span>' : ''}</div>
        <div class="sd-dates">${a.start} to ${a.end}</div>
      `;

      if (hasPD) {
        const pdContainer = document.createElement("div");
        pdContainer.className = "pd-drilldown-list";
        pdContainer.style.display = "none";
        pdContainer.style.marginTop = "8px";
        pdContainer.style.paddingTop = "6px";
        pdContainer.style.borderTop = "1px solid rgba(255,255,255,0.1)";
        pdContainer.style.fontSize = "0.75rem";

        a.pratyantardashas.forEach(p => {
          const row = document.createElement("div");
          row.style.display = "flex";
          row.style.justifyContent = "space-between";
          row.style.padding = "2px 0";
          row.innerHTML = `<span style="color:#f7d58b;font-weight:600;">${m.lord}-${a.lord}-${p.lord}</span><span style="color:#94a3b8;">${p.start} &rarr; ${p.end}</span>`;
          pdContainer.appendChild(row);
        });

        card.appendChild(pdContainer);
        card.addEventListener("click", (e) => {
          e.stopPropagation();
          pdContainer.style.display = pdContainer.style.display === "none" ? "block" : "none";
        });
      }

      subGrid.appendChild(card);
    });

    subContent.appendChild(subGrid);
    mDiv.appendChild(header);
    mDiv.appendChild(subContent);

    header.addEventListener("click", () => {
      subContent.style.display = subContent.style.display === "none" ? "block" : "none";
    });

    container.appendChild(mDiv);
  });

  const tbodyY = document.getElementById("tbody-yogini");
  tbodyY.innerHTML = "";
  d.yogini.forEach(y => {
    const tr = document.createElement("tr");
    const yrsLabel = y.total_years ? `${y.total_years} Yrs${y.is_balance ? ` (${y.years} rem)` : ""}` : `${y.years} Yrs`;
    const subsTip = (y.sub_periods || []).map(s => `${s.name} ${s.start}\u2192${s.end}`).join("; ");
    tr.innerHTML = `
      <td class="val-bold">${y.name}</td>
      <td>${y.lord}</td>
      <td title="${subsTip.replace(/"/g, "&quot;")}">${yrsLabel}</td>
      <td>${y.start}</td>
      <td>${y.end}</td>
    `;
    tbodyY.appendChild(tr);
  });

  const tbodyC = document.getElementById("tbody-char");
  tbodyC.innerHTML = "";
  d.char_dasha.forEach(c => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${c.sign}</td>
      <td>${c.years} Yrs</td>
      <td>${c.start}</td>
      <td>${c.end}</td>
    `;
    tbodyC.appendChild(tr);
  });

  const tbodyLK = document.getElementById("tbody-lalkitab-dasha");
  tbodyLK.innerHTML = "";
  d.lal_kitab_dasha.forEach(lk => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${lk.planet}</td>
      <td>${lk.years} Yrs</td>
      <td>Cycle ${lk.cycle}</td>
      <td>${lk.start}</td>
      <td>${lk.end}</td>
    `;
    tbodyLK.appendChild(tr);
  });
}

// RENDER JAIMINI & FRIENDSHIP
function renderJaiminiAndFriendship() {
  const d = state.currentData;
  const j = d.jaimini;

  const tbodyK = document.getElementById("tbody-chara-karakas");
  tbodyK.innerHTML = "";
  j.chara_karakas.forEach(k => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold text-accent">${k.title}</td>
      <td>${k.significance}</td>
      <td class="val-bold">${k.planet}</td>
      <td>${k.dms}</td>
    `;
    tbodyK.appendChild(tr);
  });

  document.getElementById("karakamsa-footer-info").innerHTML = `
    <p><strong>Atmakaraka (AK):</strong> ${j.atmakaraka}</p>
    <p><strong>Karakamsa Sign:</strong> ${j.karakamsa_sign_name} (Navamsha D9 sign occupied by AK)</p>
    <p><strong>Swamsa Lagna:</strong> ${j.karakamsa_sign_name} matrix for spiritual and karmic destiny.</p>
  `;

  const tbodyA = document.getElementById("tbody-avasthas");
  tbodyA.innerHTML = "";
  Object.keys(j.avasthas).forEach(p => {
    const av = j.avasthas[p];
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${p}</td>
      <td>${av.baladi}</td>
      <td>${av.jagratadi}</td>
      <td>${av.deeptadi}</td>
    `;
    tbodyA.appendChild(tr);
  });

  renderFriendshipGrids();
}

function renderFriendshipGrids() {
  const d = state.currentData;
  const planets = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"];

  const tbodyT = document.getElementById("tbody-temporal-friendship");
  tbodyT.innerHTML = "";
  const headerT = document.createElement("tr");
  headerT.innerHTML = `<th>Planet</th>` + planets.map(p => `<th>${p.substring(0,3)}</th>`).join("");
  tbodyT.appendChild(headerT);

  planets.forEach(p1 => {
    const tr = document.createElement("tr");
    let cells = `<td class="val-bold">${p1}</td>`;
    planets.forEach(p2 => {
      if (p1 === p2) {
        cells += `<td style="color:#64748b;font-weight:600;">—</td>`;
        return;
      }
      const val = d.temporal_friendship[p1][p2];
      const isM = val.startsWith("Mitra");
      const isS = val.startsWith("Shatru");
      const color = isM ? "#10b981" : (isS ? "#f43f5e" : "#94a3b8");
      cells += `<td style="color:${color};font-weight:600;">${isM ? 'M' : (isS ? 'S' : '-')}</td>`;
    });
    tr.innerHTML = cells;
    tbodyT.appendChild(tr);
  });

  const tbodyP = document.getElementById("tbody-panchadha-friendship");
  tbodyP.innerHTML = "";
  const headerP = document.createElement("tr");
  headerP.innerHTML = `<th>Planet</th>` + planets.map(p => `<th>${p.substring(0,3)}</th>`).join("");
  tbodyP.appendChild(headerP);

  planets.forEach(p1 => {
    const tr = document.createElement("tr");
    let cells = `<td class="val-bold">${p1}</td>`;
    planets.forEach(p2 => {
      if (p1 === p2) {
        cells += `<td style="color:#64748b;font-weight:600;">—</td>`;
        return;
      }
      const val = d.panchadha_friendship[p1][p2];
      let abbr = "Sam";
      let color = "#94a3b8";
      if (val.startsWith("Adhi-Mitra")) { abbr = "AM"; color = "#38bdf8"; }
      else if (val.startsWith("Mitra")) { abbr = "Mit"; color = "#10b981"; }
      else if (val.startsWith("Adhi-Shatru")) { abbr = "AS"; color = "#f43f5e"; }
      else if (val.startsWith("Shatru")) { abbr = "Sht"; color = "#fb923c"; }
      cells += `<td style="color:${color};font-weight:600;">${abbr}</td>`;
    });
    tr.innerHTML = cells;
    tbodyP.appendChild(tr);
  });
}

// RENDER KP SYSTEM
function renderKPSystem() {
  const d = state.currentData;
  const rp = d.kp_ruling_planets;

  const kContainer = document.getElementById("kp-ruling-container");
  kContainer.innerHTML = `
    <div class="kpi-card"><div class="kpi-label">Asc Sign Lord</div><div class="kpi-value">${rp.lagna_rasi_lord}</div></div>
    <div class="kpi-card"><div class="kpi-label">Asc Nak Lord</div><div class="kpi-value">${rp.lagna_nak_lord}</div></div>
    <div class="kpi-card"><div class="kpi-label">Asc Sub Lord</div><div class="kpi-value text-accent">${rp.lagna_sub_lord}</div></div>
    <div class="kpi-card"><div class="kpi-label">Moon Sign Lord</div><div class="kpi-value">${rp.moon_rasi_lord}</div></div>
    <div class="kpi-card"><div class="kpi-label">Moon Nak Lord</div><div class="kpi-value">${rp.moon_nak_lord}</div></div>
    <div class="kpi-card"><div class="kpi-label">Moon Sub Lord</div><div class="kpi-value text-accent">${rp.moon_sub_lord}</div></div>
    <div class="kpi-card"><div class="kpi-label">Day Lord</div><div class="kpi-value">${rp.day_lord}</div></div>
  `;

  const tbodyC = document.getElementById("tbody-kp-cusps");
  tbodyC.innerHTML = "";
  d.kp_cusps.forEach(c => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">Cusp ${c.cusp}</td>
      <td>${c.dms}</td>
      <td>${c.sign}</td>
      <td>${c.sign_lord}</td>
      <td>${c.nakshatra}</td>
      <td>${c.nak_lord}</td>
      <td class="val-bold text-accent">${c.sub_lord}</td>
      <td>${c.sub_sub_lord}</td>
    `;
    tbodyC.appendChild(tr);
  });

  const tbodyS = document.getElementById("tbody-kp-significators");
  tbodyS.innerHTML = "";
  d.kp_significators.forEach(s => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">House ${s.house}</td>
      <td>${s.lord}</td>
      <td>${s.occupants}</td>
      <td>${s.level1}</td>
      <td>${s.level2}</td>
      <td>${s.level3}</td>
      <td>${s.level4}</td>
    `;
    tbodyS.appendChild(tr);
  });
}

// RENDER LAL KITAB, SADE SATI & MATRIX
function renderLalKitabAndSadeSati() {
  const d = state.currentData;

  const tbodyLK = document.getElementById("tbody-lalkitab-table");
  tbodyLK.innerHTML = "";
  d.lal_kitab_table.forEach(r => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${r.planet}</td>
      <td class="val-bold">House ${r.house}</td>
      <td>${r.sign}</td>
      <td>${r.soya}</td>
      <td>${r.kismat}</td>
      <td>${r.jaganewala}</td>
      <td>${r.nature}</td>
    `;
    tbodyLK.appendChild(tr);
  });

  const tbodySS = document.getElementById("tbody-sade-sati");
  tbodySS.innerHTML = "";
  d.sade_sati.sade_sati_phases.forEach(p => {
    const tr = document.createElement("tr");
    const isAct = p.status === "Active";
    tr.innerHTML = `
      <td>${p.cycle}</td>
      <td class="val-bold">${p.phase}</td>
      <td>${p.shani_rashi}</td>
      <td>${p.start}</td>
      <td>${p.end}</td>
      <td><span class="badge ${isAct ? 'badge-accent' : ''}">${p.status}</span></td>
    `;
    tbodySS.appendChild(tr);
  });
  (d.sade_sati.dhaiya_info || []).forEach(p => {
    if (!p.start || !p.end) return;
    const tr = document.createElement("tr");
    const isAct = p.status === "Active";
    tr.innerHTML = `
      <td>Dhaiya</td>
      <td class="val-bold">${p.name}</td>
      <td>${p.sign}</td>
      <td>${p.start}</td>
      <td>${p.end}</td>
      <td><span class="badge ${isAct ? 'badge-accent' : ''}">${p.status}</span></td>
    `;
    tbodySS.appendChild(tr);
  });

  const tbodyM = document.getElementById("tbody-shodashvarga-matrix");
  tbodyM.innerHTML = "";
  d.shodashvarga_bhav_matrix.forEach(row => {
    const tr = document.createElement("tr");
    tr.innerHTML = `
      <td class="val-bold">${row.body}</td>
      <td>${row.D1}</td><td>${row.D2}</td><td>${row.D3}</td><td>${row.D4}</td>
      <td>${row.D7}</td><td>${row.D9}</td><td>${row.D10}</td><td>${row.D12}</td>
      <td>${row.D16}</td><td>${row.D20}</td><td>${row.D24}</td><td>${row.D27}</td>
      <td>${row.D30}</td><td>${row.D40}</td><td>${row.D45}</td><td>${row.D60}</td>
    `;
    tbodyM.appendChild(tr);
  });
}

// ---------- Export: Markdown download + Copy-for-AI ----------
const AI_INSTRUCTIONS = `### Instructions for Analysis & Interpretation

1. **Wait for All Files Before Interpreting:**
   Analyze the charts and numbers provided in this message and store them in your working memory, but **do not output your reading yet**. I will upload additional files and data in my next message(s). Only reply with a brief confirmation that you have processed this batch. Once I confirm all files are uploaded, merge and cross-reference everything into one unified analysis.

2. **No Context or Personalization:**
   Do not use any outside chat history or pre-existing personalization. Do not ask me about my current life situation, career, or relationships—you must deduce everything happening in my life strictly from the charts and numbers yourself.

3. **Original Synthesis Only:**
   Do not use generic, copy-pasted textbook or eBook definitions. Synthesize the planetary placements, aspects, and numerological patterns simultaneously to form your own deep, direct interpretation.

4. **Comprehensive Scope & Luck Meter (0–100%):**
   When generating the final reading, cover every aspect of my life from minor daily dynamics to major life themes. For each area:
   * Identify the specific activities, events, or phases that are likely happening right now.
   * Assign a **Luck & Success Meter (out of 100%)** to rate how well each specific activity and life aspect is currently going.`;

const VARGAS = ["D1","D2","D3","D4","D7","D9","D10","D12","D16","D20","D24","D27","D30","D40","D45","D60"];
const MONTHS_SHORT = ["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"];

function expVal(v) { return (v === undefined || v === null || v === "" || (typeof v === "number" && !isFinite(v))) ? "-" : v; }

function fmtExpDate(iso) {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso || "");
  if (!m) return iso || "-";
  return `${m[3]}-${MONTHS_SHORT[parseInt(m[2], 10) - 1] || m[2]}-${m[1]}`;
}

function fmtExpTime(t) {
  const m = /^(\d{1,2}):(\d{2})(?::(\d{2}))?$/.exec((t || "").trim());
  if (!m) return t || "-";
  let h = parseInt(m[1], 10);
  const ap = h >= 12 ? "PM" : "AM";
  h = h % 12; if (h === 0) h = 12;
  return `${String(h).padStart(2, "0")}:${m[2]} ${ap}`;
}

function buildExportText() {
  const d = state.currentData;
  if (!d) return "";
  const L = [];
  const name = document.getElementById("input-name").value || "-";
  const dateRaw = document.getElementById("input-date").value || "";
  const timeRaw = document.getElementById("input-time").value || "";
  const gender = document.getElementById("input-gender").value || "Male";
  const city = document.getElementById("input-city").value || "-";
  const lat = document.getElementById("input-lat").value || "-";
  const lon = document.getElementById("input-lon").value || "-";
  const tz = document.getElementById("input-tz").value || "-";
  const b = d.birth_details || {};
  const p = d.panchanga || {};
  const tithi = p.tithi || {}, yoga = p.yoga || {}, karana = p.karana || {}, vara = p.vara || {};

  L.push(`### Birth Details`);
  L.push(`* Name: ${name}`);
  L.push(`* Date of Birth: ${fmtExpDate(dateRaw)}`);
  L.push(`* Time of Birth: ${fmtExpTime(timeRaw)}`);
  L.push(`* Gender: ${gender}`);
  L.push(`* Location of Birth: ${city} (Lat ${lat}, Lon ${lon}, UTC${parseFloat(tz) >= 0 ? "+" : ""}${tz})`);
  L.push(``);
  L.push(`---`);
  L.push(``);
  L.push(AI_INSTRUCTIONS);
  L.push(``);
  L.push(`---`);
  L.push(``);
  L.push(`### Kundali Data (complete calculation dump from Jyotishya Siddhanta)`);
  L.push(``);
  L.push(`**Lagna (Ascendant):** ${expVal(b.lagna_sign)} ${expVal(b.lagna_dms)} | Lord: ${expVal(b.lagna_lord)} | Nakshatra: ${expVal(b.lagna_nakshatra)} (${expVal(b.lagna_nak_lord)})`);
  L.push(`**Moon Sign (Rashi):** ${expVal(b.rasi_name)} | Lord: ${expVal(b.rasi_lord)} | Nakshatra: ${expVal(b.moon_nakshatra)} (${expVal(b.moon_nak_lord)})`);
  L.push(`**Sun Sign:** Indian ${expVal(b.sun_sign_indian)} | Western ${expVal(b.sun_sign_western)}`);
  L.push(`**Ayanamsa:** Lahiri ${expVal(b.ayanamsa_lahiri)} | KP ${expVal(b.ayanamsa_kp)} | Julian Day ${expVal(b.julian_day)} | Sidereal Time ${expVal(b.sidereal_time)} | Obliquity ${expVal(b.obliquity)}`);
  L.push(``);
  L.push(`#### Panchanga`);
  L.push(`* Tithi: ${expVal(tithi.name)} (${expVal(tithi.paksha)}, ${expVal(tithi.pct)}% elapsed)`);
  L.push(`* Yoga: ${expVal(yoga.name)} (#${expVal(yoga.index)}, ${expVal(yoga.pct)}%) | Karana: ${expVal(karana.name)} | Vara: ${expVal(vara.name)} (Lord ${expVal(vara.lord)})`);
  L.push(`* Sunrise: ${expVal(p.sunrise)} | Sunset: ${expVal(p.sunset)} | Day: ${expVal(p.day_duration)} | Night: ${expVal(p.night_duration)}`);
  L.push(`* Ishtkaal: ${expVal(p.ishtkaal)} | LMT: ${expVal(p.lmt)} | GMT: ${expVal(p.gmt)}`);
  const av = d.avkahada || {};
  L.push(``);
  L.push(`#### Avkahada`);
  L.push(`* Varna: ${expVal(av.varna)} | Vashya: ${expVal(av.vashya)} | Yoni: ${expVal(av.yoni)} | Gana: ${expVal(av.gana)} | Nadi: ${expVal(av.nadi)} | Tatva: ${expVal(av.tatva)} | Paya: ${expVal(av.paya)} | Varna Lord: ${expVal(av.varna_lord)}`);
  const g = d.ghatak || {};
  L.push(``);
  L.push(`#### Ghatak Chakra`);
  L.push(`* Bad Day: ${expVal(g.bad_day)} | Month: ${expVal(g.bad_month)} | Tithi: ${expVal(g.bad_tithi)} | Nakshatra: ${expVal(g.bad_nak)} | Prahar: ${expVal(g.bad_prahar)} | Rasi: ${expVal(g.bad_rasi)} | Lagna: ${expVal(g.bad_lagna)} | Yoga: ${expVal(g.bad_yoga)} | Karan: ${expVal(g.bad_karan)} | Planets: ${expVal(g.bad_planets)}`);
  L.push(``);
  L.push(`#### Planetary Positions`);
  (d.planets_summary || []).forEach(pl => {
    const st = [pl.is_retrograde ? "Retrograde" : "Direct", pl.is_combust ? "Combust" : null].filter(Boolean).join(", ");
    L.push(`* ${pl.name}: ${expVal(pl.sign)} ${expVal(pl.degree_str)} | House ${expVal(pl.house)} | ${expVal(pl.nakshatra)} Pada ${expVal(pl.pada)} (${expVal(pl.nak_lord)}) | Speed ${expVal(pl.speed)}/day | ${st}`);
  });
  L.push(``);
  L.push(`#### Chalit Cusps (Bhava Arambha | Madhya | Anta)`);
  (d.chalit_cusps || []).forEach(c => {
    L.push(`* Bhava ${c.house} (${expVal(c.sign)}): ${expVal(c.begin_str)} | ${expVal(c.mid_str)} | ${expVal(c.end_str)}`);
  });
  L.push(``);
  L.push(`#### Shadbala (Total Rupas | Ratio | Rank)`);
  ["Sun","Moon","Mars","Mercury","Jupiter","Venus","Saturn"].forEach(pl => {
    const r = (d.shadbala || {})[pl];
    if (r) L.push(`* ${pl}: ${expVal(r.total_rupas)} rupas (${expVal(r.total_virupas)} virupas) | Sthana ${expVal(r.sthana_bala)} | Kala ${expVal(r.kala_bala)} | Ratio ${expVal(r.ratio)} (min ${expVal(r.min_requirement)}) | Rank #${expVal(r.relative_rank)}`);
  });
  L.push(``);
  L.push(`#### Bhavabala (House Strengths)`);
  (d.bhavabala || []).forEach(bh => {
    L.push(`* House ${bh.house} (${expVal(bh.sign)}, Lord ${expVal(bh.lord)}): ${expVal(bh.total_rupas)} rupas | Rank #${expVal(bh.relative_rank)}`);
  });
  const sav = ((d.ashtakvarga || {}).sav) || [];
  L.push(``);
  L.push(`#### Ashtakvarga (SAV per sign, Aries to Pisces)`);
  L.push(`* SAV: ${sav.join(", ")} | Total ${sav.reduce((a, x) => a + (x || 0), 0)}`);
  Object.keys((d.ashtakvarga || {}).bav || {}).forEach(pl => {
    const row = d.ashtakvarga.bav[pl] || [];
    L.push(`* BAV ${pl}: ${row.join(", ")} | Total ${row.reduce((a, x) => a + (x || 0), 0)}`);
  });
  L.push(``);
  L.push(`#### Planetary Aspects (Western)`);
  ((d.aspects || {}).planetary_aspects || []).forEach(a => {
    L.push(`* ${a.planet1} - ${a.planet2}: ${expVal(a.aspect)} | Orb ${expVal(a.orb)} | Weight ${expVal(a.weight)}% | ${expVal(a.nature)}`);
  });
  L.push(`#### Vedic Graha Drishti`);
  ((d.aspects || {}).vedic_aspects || []).forEach(a => {
    L.push(`* ${a.planet1} -> ${a.planet2}: ${expVal(a.aspect)} (sep ${expVal(a.actual_diff)}°)`);
  });
  L.push(`#### Chalit Cusp Aspects`);
  ((d.aspects || {}).chalit_aspects || []).forEach(a => {
    L.push(`* House ${a.house} - ${a.planet}: ${expVal(a.aspect)} | Orb ${expVal(a.orb)} | Weight ${expVal(a.weight)}%`);
  });
  L.push(`#### KP Cusp Aspects`);
  ((d.aspects || {}).kp_aspects || []).forEach(a => {
    L.push(`* Cusp ${a.cusp} - ${a.planet}: ${expVal(a.aspect)} | Orb ${expVal(a.orb)} | Weight ${expVal(a.weight)}%`);
  });
  const v = d.vimshottari || {};
  L.push(``);
  L.push(`#### Vimshottari Dasha`);
  L.push(`* Balance at birth: ${expVal(v.balance)}`);
  (v.mahadashas || []).forEach(m => {
    const tot = m.total_years || m.years;
    const lbl = m.is_balance ? `${tot} yrs total, ${m.years} remaining` : `${m.years} yrs`;
    L.push(`* ${m.lord} Mahadasha (${lbl}): ${m.start} to ${m.end}`);
    (m.antardashas || []).forEach(a => {
      const pds = (a.pratyantardashas || []).map(x => `${x.lord} (${x.start} to ${x.end})`).join("; ");
      L.push(`  - ${m.lord}-${a.lord}: ${a.start} to ${a.end}${pds ? ` | Pratyantar: ${pds}` : ""}`);
    });
  });
  L.push(``);
  L.push(`#### Yogini Dasha (36-year cycle)`);
  (d.yogini || []).forEach(y => {
    L.push(`* ${y.name} (${y.lord}, ${y.total_years || y.years} yrs${y.is_balance ? `, ${y.years} remaining` : ""}): ${y.start} to ${y.end}`);
    (y.sub_periods || []).forEach(s => {
      L.push(`  - ${y.name}-${s.name} (${s.lord}): ${s.start} to ${s.end}`);
    });
  });
  L.push(``);
  L.push(`#### Char Dasha (Jaimini)`);
  (d.char_dasha || []).forEach(c => L.push(`* ${c.sign} (${c.years} yrs): ${c.start} to ${c.end}`));
  L.push(``);
  L.push(`#### Lal Kitab Dasha (35-year cycle)`);
  (d.lal_kitab_dasha || []).forEach(lk => L.push(`* ${lk.planet} (${lk.years} yrs, Cycle ${lk.cycle}): ${lk.start} to ${lk.end}`));
  const j = d.jaimini || {};
  L.push(``);
  L.push(`#### Jaimini`);
  (j.chara_karakas || []).forEach(k => L.push(`* ${k.title} (${k.significance}): ${k.planet} ${k.dms || ""}`.trim()));
  L.push(`* Atmakaraka: ${expVal(j.atmakaraka)} | Karakamsa: ${expVal(j.karakamsa_sign_name)}`);
  Object.keys(j.avasthas || {}).forEach(pl => {
    const a = j.avasthas[pl] || {};
    L.push(`* Avastha ${pl}: Baladi ${expVal(a.baladi)} | Jagratadi ${expVal(a.jagratadi)} | Deeptadi ${expVal(a.deeptadi)}`);
  });
  const frPlanets = ["Sun","Moon","Mars","Mercury","Jupiter","Venus","Saturn"];
  const short = s => String(s || "-").split(" ")[0].slice(0, 3);
  if (d.temporal_friendship) {
    L.push(``);
    L.push(`#### Temporal Friendship (M = friend, S = enemy, - = neutral)`);
    frPlanets.forEach(p1 => {
      L.push(`* ${p1}: ` + frPlanets.map(p2 => p1 === p2 ? "x" : (/^Mitra/.test(d.temporal_friendship[p1][p2] || "") ? "M" : (/^Shatru/.test(d.temporal_friendship[p1][p2] || "") ? "S" : "-"))).join(" "));
    });
  }
  if (d.panchadha_friendship) {
    L.push(``);
    L.push(`#### Panchadha Maitri`);
    frPlanets.forEach(p1 => {
      L.push(`* ${p1}: ` + frPlanets.map(p2 => p1 === p2 ? "x" : short(d.panchadha_friendship[p1][p2])).join(" "));
    });
  }
  const rp = d.kp_ruling_planets || {};
  L.push(``);
  L.push(`#### KP System`);
  L.push(`* Ruling Planets - Lagna: Sign ${expVal(rp.lagna_rasi_lord)} | Nak ${expVal(rp.lagna_nak_lord)} | Sub ${expVal(rp.lagna_sub_lord)} || Moon: Sign ${expVal(rp.moon_rasi_lord)} | Nak ${expVal(rp.moon_nak_lord)} | Sub ${expVal(rp.moon_sub_lord)} || Day Lord: ${expVal(rp.day_lord)}`);
  (d.kp_cusps || []).forEach(c => {
    L.push(`* Cusp ${c.cusp}: ${expVal(c.sign)} ${expVal(c.dms)} | Nak ${expVal(c.nakshatra)} (${expVal(c.nak_lord)}) | Sub ${expVal(c.sub_lord)} | Sub-Sub ${expVal(c.sub_sub_lord)}`);
  });
  (d.kp_significators || []).forEach(s => {
    L.push(`* House ${s.house} (Lord ${expVal(s.lord)}, Occupants ${expVal(s.occupants)}): L1 ${expVal(s.level1)} | L2 ${expVal(s.level2)} | L3 ${expVal(s.level3)} | L4 ${expVal(s.level4)}`);
  });
  L.push(``);
  L.push(`#### Lal Kitab Table`);
  (d.lal_kitab_table || []).forEach(r => {
    L.push(`* ${r.planet}: House ${r.house} ${expVal(r.sign)} | Soya ${expVal(r.soya)} | Kismat ${expVal(r.kismat)} | Jaganewala ${expVal(r.jaganewala)} | ${expVal(r.nature)}`);
  });
  L.push(``);
  L.push(`#### Sade Sati`);
  ((d.sade_sati || {}).sade_sati_phases || []).forEach(s => {
    L.push(`* ${expVal(s.cycle)} ${expVal(s.phase)} (Saturn in ${expVal(s.shani_rashi)}): ${expVal(s.start)} to ${expVal(s.end)} [${expVal(s.status)}]`);
  });
  L.push(`#### Chhota Panoti (Dhaiya)`);
  ((d.sade_sati || {}).dhaiya_info || []).forEach(s => {
    if (!s.start || !s.end) return;
    L.push(`* ${expVal(s.name)} (Saturn in ${expVal(s.sign)}): ${expVal(s.start)} to ${expVal(s.end)} [${expVal(s.status)}]`);
  });
  const vp = d.varshphal || {};
  const ZODIAC = ["Aries","Taurus","Gemini","Cancer","Leo","Virgo","Libra","Scorpio","Sagittarius","Capricorn","Aquarius","Pisces"];
  const vpSignName = (lon) => (lon === undefined || lon === null || isNaN(lon)) ? "-" : ZODIAC[signOf(lon)];
  L.push(``);
  L.push(`#### Varshphal (Solar Return ${expVal(vp.year)})`);
  L.push(`* Varshphal Lagna: ${expVal(vp.varshphal_lagna_sign)} (Lord ${expVal(vp.varshphal_lagna_lord)}) | Muntha: ${expVal(vp.muntha_sign)} (Lord ${expVal(vp.muntha_lord)}, House ${expVal(vp.muntha_house)} from Varsha Lagna)`);
  Object.keys(vp.planets || {}).forEach(pn => {
    const pl = vp.planets[pn] || {};
    const degIn = (pl.sidereal === undefined || pl.sidereal === null || isNaN(pl.sidereal)) ? "-" : (norm360(pl.sidereal) % 30).toFixed(2);
    L.push(`* Varshphal ${pn}: ${degIn} in ${vpSignName(pl.sidereal)}${pl.is_retrograde ? " (R)" : ""}${pl.is_combust ? " (C)" : ""}`);
  });
  L.push(``);
  L.push(`#### Shodashvarga Matrix (sign and house from Lagna per varga)`);
  (d.shodashvarga_bhav_matrix || []).forEach(row => {
    L.push(`* ${row.body}: ` + VARGAS.map(k => `${k} ${expVal(row[k])}`).join(" | "));
  });
  L.push(``);
  L.push(`---`);
  L.push(`*Generated by Jyotishya Siddhanta single-page suite. Paste this whole message to your AI for interpretation.*`);
  return L.join("\n");
}

function exportFilename() {
  const name = (document.getElementById("input-name").value || "kundali").trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "kundali";
  const date = (document.getElementById("input-date").value || "").replace(/-/g, "") || "nodate";
  const suffix = state.dobOnlyData ? "-dob-only" : "";
  return `kundali-${name}-${date}${suffix}.md`;
}

function currentExportText() {
  if (state.dobOnlyData) return state.dobOnlyMarkdown || "";
  return buildExportText();
}

function downloadMarkdown() {
  if (!state.currentData) { alert("Please calculate the Kundali first."); return; }
  const text = currentExportText();
  const blob = new Blob([text], { type: "text/markdown;charset=utf-8" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = exportFilename();
  document.body.appendChild(a);
  a.click();
  setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 500);
}

async function copyForAI(btn) {
  if (!state.currentData) { alert("Please calculate the Kundali first."); return false; }
  const text = currentExportText();
  const done = async (ok) => {
    if (btn) {
      const orig = btn.innerHTML;
      btn.innerHTML = ok ? "✓ Copied!" : "Copy failed — use Download .md";
      setTimeout(() => { btn.innerHTML = orig; }, 2200);
    }
    return ok;
  };
  try {
    await navigator.clipboard.writeText(text);
    return done(true);
  } catch (e) {
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand("copy");
      ta.remove();
      return done(ok);
    } catch (e2) {
      return done(false);
    }
  }
}

// EXTENDED MODULES (upagrahas, gochara, muhurta, sudarshana, arudha, argala, houses, deep dashas, mangal dosha)
function renderExtendedModules() {
  const d = state.currentData;
  if (!d) return;
  const esc = (v) => String(v == null ? '' : v)
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const set = (id, html) => { const el = document.getElementById(id); if (el) el.innerHTML = html; };
  const rows = (id, list) => set(id, (list || []).map(r =>
    '<tr>' + r.map(c => `<td>${c}</td>`).join('') + '</tr>').join(''));

  const mg = d.mangal_dosha || {};
  const mh = mg.houses || {};
  set('ext-mangal',
    `<p><b>Mars:</b> ${esc(mg.mars_sign)} &middot; <b>From Lagna:</b> ${esc(mh.Lagna)} &middot; ` +
    `<b>From Moon:</b> ${esc(mh.Moon)} &middot; <b>From Venus:</b> ${esc(mh.Venus)}</p>` +
    `<p><b>Dosha:</b> ${mg.has_dosha ? 'Yes' : 'No'} &middot; ` +
    `<b>Cancellations:</b> ${esc((mg.cancellations || []).join(', ') || 'none')}</p>` +
    `<p class="table-hint">${esc(mg.rule || '')}</p>`);

  rows('tbody-upagrahas', ((d.upagrahas || {}).entries || []).map(u => [
    esc(u.name) + (u.is_primary ? '' : ' (repeat)'), esc(u.sign), esc(u.degree),
    esc(u.nakshatra), esc(u.pada), esc(u.house_from_lagna), esc(u.source)]));

  const go = d.gochara || {};
  set('ext-gochara-date', `Transits for ${esc(go.as_of)} &middot; favourable houses are counted from the natal Moon. ${esc(go.note || '')}`);
  rows('tbody-gochara', (go.positions || []).map(g => [
    esc(g.planet), esc(g.sign), esc(g.degree) + (g.is_retrograde ? ' (R)' : ''),
    esc(g.nakshatra) + ' p' + esc(g.pada), esc(g.house_from_lagna), esc(g.house_from_moon),
    g.favourable ? '<span style="color:var(--green);font-weight:700">Favourable</span>'
                 : '<span style="color:var(--red);font-weight:700">Not favourable</span>']));

  const mu = d.muhurta || {};
  const rk = mu.rahu_kaal || {}, yg = mu.yamaganda || {}, gk = mu.gulika_kaal || {};
  set('ext-muhurta',
    `<p><b>${esc(mu.date)}</b> &middot; Sunrise ${esc(mu.sunrise)} &middot; Sunset ${esc(mu.sunset)} &middot; Next sunrise ${esc(mu.next_sunrise)}</p>` +
    `<p><b>Rahu Kaal:</b> ${esc(rk.start)}-${esc(rk.end)} &middot; ` +
    `<b>Yamaganda:</b> ${esc(yg.start)}-${esc(yg.end)} &middot; ` +
    `<b>Gulika Kaal:</b> ${esc(gk.start)}-${esc(gk.end)}</p>` +
    `<p class="table-hint">${esc(mu.note || '')}</p>`);
  rows('tbody-choghadiya', (mu.choghadiya || []).map(c => [
    esc(c.period), esc(c.name), esc(c.start), esc(c.end),
    c.quality === 'Good' ? '<b style="color:var(--green)">Good</b>'
                         : '<b style="color:var(--red)">Bad</b>']));
  rows('tbody-hora', (mu.hora || []).map(h => [
    esc(h.number), esc(h.lord), esc(h.period), esc(h.start), esc(h.end)]));

  const sw = d.sudarshana_chakra || {};
  set('ext-sudarshana-age', `Age ${esc(sw.age)} &middot; active house ${esc(sw.active_house)} (one house per year, 12-year cycle). ${esc(sw.note || '')}`);
  const sRows = [];
  Object.entries(sw.wheels || {}).forEach(([wheel, houses]) =>
    (houses || []).forEach(h => sRows.push([
      esc(wheel), esc(h.house), esc(h.sign), esc(h.lord),
      esc((h.planets || []).join(', ') || '-'), h.active_for_age ? '<b>Active</b>' : ''])));
  rows('tbody-sudarshana', sRows);

  rows('tbody-arudha', Object.entries((d.arudha_padas || {}).padas || {}).map(([k, v]) => [
    esc(k), esc(v.house_sign), esc(v.lord), esc(v.lord_sign), esc(v.arudha_sign),
    v.exception_applied ? 'Yes' : '']));

  rows('tbody-argala', ((d.argala || {}).rows || []).map(r => [
    esc(r.house), esc(r.argala_count), esc(r.virodha_count), esc(r.net)]));

  rows('tbody-house-systems', ((d.house_systems || {}).planets || []).map(p => [
    esc(p.name), esc(p.whole_sign), esc(p.equal_house), esc(p.sripati_chalit), esc(p.kp_placidus)]));

  const vd = d.vimshottari_deep || {};
  const ch = vd.chain || {};
  set('ext-vimdeep',
    `<p><b>As of ${esc(vd.as_of)}:</b> MD ${esc(ch.mahadasha)} &rarr; AD ${esc(ch.antardasha)} ` +
    `&rarr; PD ${esc(ch.pratyantardasha)} &rarr; SD ${esc(ch.sookshma)} &rarr; PrD ${esc(ch.prana)}</p>`);
  rows('tbody-prana', (vd.prana || []).map(p => [esc(p.lord), esc(p.start), esc(p.end), esc(p.days)]));

  const as = d.ashtottari || {};
  const ap = as.applicability || {};
  set('ext-ashtottari',
    `<p><b>Balance:</b> ${esc(as.balance)} &middot; <b>Group lord:</b> ${esc(as.group_lord)} &middot; ` +
    `<b>Applies:</b> ${ap.applies == null ? '-' : (ap.applies ? 'Yes' : 'No')}</p>` +
    `<p class="table-hint">${esc(as.note || '')}</p>`);
  rows('tbody-ashtottari', (as.mahadashas || []).map(m => [
    esc(m.lord) + (m.is_balance ? ' (balance)' : ''), esc(m.start), esc(m.end), esc(m.years),
    esc((m.antardashas || []).map(a => `${a.lord}: ${a.start} \u2192 ${a.end}`).join(' | '))]));
}

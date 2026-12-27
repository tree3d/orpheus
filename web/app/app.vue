<script setup lang="ts">
const route = useRoute()
// A link to the page you are on goes nowhere, so there these scroll instead.
const tunes = computed(() => (route.path === '/' ? route.fullPath : '/#tunes'))

function behavior(): ScrollBehavior {
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth'
}

function toTunes() {
  if (route.path === '/') document.getElementById('tunes')?.scrollIntoView({ behavior: behavior() })
}

function toTop() {
  if (route.fullPath === '/') window.scrollTo({ top: 0, behavior: behavior() })
}
</script>

<template>
  <div>
    <header class="bar on-lapis no-print">
      <div class="wrap">
        <NuxtLink to="/" class="name lettering" @click="toTop">Orpheus</NuxtLink>
        <nav aria-label="Main">
          <NuxtLink :to="tunes" @click="toTunes"><img src="/art/icon-library.webp" alt="" />Tunes</NuxtLink>
          <NuxtLink to="/compose"><img src="/art/icon-compose.webp" alt="" />Compose</NuxtLink>
        </nav>
      </div>
    </header>
    <NuxtPage />
  </div>
</template>

<style scoped>
.bar {
  background-color: var(--lapis-deep);
}

.bar .wrap {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 64px;
}

.name {
  color: var(--gold);
  font-size: 2.3rem;
  text-decoration: none;
}

nav {
  display: flex;
  gap: 6px;
}

nav a {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 48px;
  padding: 2px 16px 2px 6px;
  clip-path: var(--cut-a);
  background: var(--stone-dim);
  color: var(--ink);
  font-weight: 700;
  text-decoration: none;
}

nav a:last-child {
  clip-path: var(--cut-b);
}

nav a:hover {
  background: var(--stone-lit);
}

nav a.router-link-exact-active {
  background: var(--gold);
}

nav a:focus-visible {
  outline-color: var(--ink);
  outline-offset: -5px;
}

nav img {
  width: 40px;
  height: 40px;
}

@media (max-width: 480px) {
  nav a {
    padding-right: 10px;
    gap: 4px;
  }

  nav img {
    width: 32px;
    height: 32px;
  }

  .name {
    font-size: 1.9rem;
  }
}
</style>

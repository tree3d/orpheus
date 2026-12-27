<script setup lang="ts">
import type { ListedTune } from '~/utils/types'
import { api, messageOf } from '~/utils/api'
import { keyName, laidBars, plural } from '~/utils/words'

const tunes = ref<ListedTune[] | null>(null)
const trouble = ref('')

onMounted(async () => {
  try {
    tunes.value = await api.tunes()
  } catch (e) {
    trouble.value = messageOf(e)
  }
})

function progressOf(tune: ListedTune) {
  const laid = laidBars(tune)
  if (laid === tune.bar_count) return 'All laid'
  if (laid) return `${laid} of ${plural(tune.bar_count, 'bar')} laid`
  return tune.progress.passes ? 'Started' : 'Not started'
}
</script>

<template>
  <main>
    <section class="frieze on-lapis">
      <img src="/art/orpheus.webp" alt="A mosaic of Orpheus playing his lyre to a ring of listening animals" />
      <div class="wrap">
        <h1>Play until the animals gather</h1>
        <p>Make a tune, then learn it bar by bar. Each bar you master lays more of its mosaic.</p>
        <NuxtLink to="/compose" class="act"><img src="/art/icon-compose.webp" alt="" />Compose a tune</NuxtLink>
      </div>
    </section>

    <section id="tunes" class="wrap tunes" aria-labelledby="tunes-title">
      <h2 id="tunes-title">Your tunes</h2>
      <p v-if="trouble" class="trouble" role="alert">{{ trouble }}</p>
      <p v-else-if="tunes?.length === 0">No tunes yet. <NuxtLink to="/compose" class="link">Compose one</NuxtLink> or paste some ABC.</p>
      <ul v-else>
        <li v-for="tune in tunes" :key="tune.id">
          <NuxtLink :to="`/tune/${tune.id}`">
            <BeastMedallion :beast="tune.beast" :bars="tune.bar_count" :best="tune.progress.best" />
            <span class="lettering">{{ tune.title }}</span>
            <span>{{ keyName(tune.key) }}, {{ tune.metre.join('/') }}</span>
            <span class="soft">{{ progressOf(tune) }}</span>
          </NuxtLink>
        </li>
      </ul>
    </section>
  </main>
</template>

<style scoped>
.frieze {
  position: relative;
  overflow: hidden;
  background-color: #1a2f78;
}

.frieze > img {
  display: block;
  width: 100%;
  height: clamp(340px, 42.8vw, 960px);
  object-fit: cover;
  object-position: 100% 35%;
}

/* Plain tiles over the stars, so nothing twinkles behind the words. */
.frieze::before {
  content: '';
  position: absolute;
  inset: 0 72% 16.5% 0;
  background: #17296e url('/art/floor-lapis.svg');
  mask-image: linear-gradient(90deg, #000 74%, transparent);
}

.frieze .wrap {
  /* Words belong to the empty left third of the picture, however wide the page is. */
  position: absolute;
  inset: 0;
  max-width: none;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  gap: 18px;
  padding-bottom: 6%;
}

h1 {
  max-width: 9.5ch;
  color: #fff;
  font-size: clamp(2.6rem, 5.6vw, 5.4rem);
  text-shadow: 0 0 14px var(--lapis-deep);
}

.frieze p {
  max-width: 29ch;
  font-size: clamp(1rem, 1.35vw, 1.25rem);
  text-shadow:
    0 0 6px var(--lapis-deep),
    0 0 14px var(--lapis-deep);
}

.tunes {
  /* Tall enough to scroll to before the tunes have loaded, or when there are few. */
  min-height: 100svh;
  padding-block: 40px 80px;
}

ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
  gap: 44px 40px;
  margin: 30px 0 0;
  padding: 0;
  list-style: none;
}

li a {
  display: grid;
  justify-items: center;
  text-align: center;
  text-decoration: none;
}

.medallion {
  width: calc(100% - 18px);
  margin-bottom: 20px;
  transition: transform 0.25s;
}

li a:hover .medallion {
  transform: rotate(-3deg) scale(1.025);
}

li a:focus-visible {
  outline-offset: 10px;
}

li .lettering {
  margin-bottom: 4px;
  font-size: 1.75rem;
}

/* On a narrow page the words get their own ground above the picture. */
@media (max-width: 860px) {
  .frieze .wrap {
    position: static;
    width: 100%;
    padding-block: 30px 26px;
  }

  .frieze {
    display: flex;
    flex-direction: column-reverse;
  }

  .frieze::before {
    display: none;
  }

  .frieze > img {
    height: 62vw;
    object-position: 78% 100%;
  }

  ul {
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 32px 20px;
  }
}
</style>

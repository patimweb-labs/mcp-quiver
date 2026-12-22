<script setup lang="ts">
import { ue } from "../sprache";

// Nutzung (Aufgabe 41): welche Werkzeuge in einem Zeitraum benutzt wurden –
// und welche nicht. Nur Summen: kein Gerät, kein Benutzer, kein einzelner
// Aufruf. Die Zahlen kommen einmal am Tag von den Clients.
//
// Die Ansicht rechnet nicht selbst: Zeitraum, Sortierung, Fehlerquote,
// Dauerbalken, Verlauf und Agentenanteile stehen in `logik/nutzung.ts` – mit
// eigenen Prüfungen und ohne Uhr.
import { computed, onMounted, ref, shallowRef } from "vue";
import { RefreshCw } from "lucide-vue-next";
import { WpButton } from "@weppelmann/components";

import { fehlertext, type Client } from "../api/client";
import type { NutzungEintrag, NutzungStand } from "../api/intern";
import Karte from "../bausteine/Karte.vue";
import Klappknopf from "../bausteine/Klappknopf.vue";
import Leer from "../bausteine/Leer.vue";
import Segmentauswahl from "../bausteine/Segmentauswahl.vue";
import Seitenkopf from "../bausteine/Seitenkopf.vue";
import Status from "../bausteine/Status.vue";
import { datum } from "../logik/format";
import { type Zustand, fehler, fertig, laedt } from "../logik/seite";
import {
  agentenanteile,
  dauer_stuecke,
  heute_utc,
  ist_leer,
  nach_eintrag,
  quote_auffaellig,
  quote_text,
  sortiere,
  verlauf,
  verlauf_pfad,
  zeitraum,
  ZEITRAEUME,
  type Richtung,
  type Sortierschluessel,
  type Zeitraum,
} from "../logik/nutzung";

const props = defineProps<{ client: Client }>();

const zustand = shallowRef<Zustand<NutzungStand>>(laedt());
const tage = ref<Zeitraum>(30);
const schluessel = ref<Sortierschluessel>("aufrufe");
const richtung = ref<Richtung>("ab");
const offen = ref<Set<string>>(new Set());
const laedtNeu = ref(false);

const stand = computed(() =>
  zustand.value.art === "fertig" ? zustand.value.daten : null,
);

const zeitOptionen = ZEITRAEUME.map((wert) => ({
  wert: String(wert),
  name: ue("{0} Tage", wert),
}));

const sortierOptionen = [
  { wert: "aufrufe", name: ue("Aufrufe") },
  { wert: "eintrag", name: ue("Eintrag") },
  { wert: "fehlerquote", name: ue("Fehlerquote") },
  { wert: "dauer", name: ue("Dauer") },
];

/** Die Zeilen in der gewählten Ordnung. */
const zeilen = computed<NutzungEintrag[]>(() => {
  const daten = stand.value;
  if (!daten) return [];
  return sortiere(daten.eintraege, schluessel.value, richtung.value);
});

/** Die Zeilen nach Eintrag gebündelt – aufklappbar wie auf der Geräteseite. */
const gruppen = computed(() => nach_eintrag(zeilen.value));

const agenten = computed(() => agentenanteile(stand.value?.agenten ?? []));

const ungenutzt = computed(() => stand.value?.ungenutzt ?? []);

const verlaufVon = computed(() => stand.value?.anfang ?? "");
const verlaufBis = computed(() => stand.value?.ende ?? "");

/** Die Dauerklassen als Balkenstücke. */
function stuecke(eintrag: NutzungEintrag) {
  return dauer_stuecke(eintrag.dauer);
}

/** `aria-sort` für eine Spalte (nur die sortierte trägt eine Richtung). */
function aria_sort(spalte: Sortierschluessel): "ascending" | "descending" | "none" {
  if (schluessel.value !== spalte) return "none";
  return richtung.value === "ab" ? "descending" : "ascending";
}

/** Wie viele Tage der Verlauf umfasst. */
const verlaufsTage = computed(() =>
  Math.max(1, verlauf([], verlaufVon.value, verlaufBis.value).length),
);

/** Der Trend als kleine Linie (48 × 16 im Kasten). */
function linie(eintrag: NutzungEintrag): string {
  return verlauf_pfad(
    verlauf(eintrag.tage, verlaufVon.value, verlaufBis.value),
    48,
    16,
  );
}

function umschalten(name: string): void {
  const neu = new Set(offen.value);
  if (neu.has(name)) neu.delete(name);
  else neu.add(name);
  offen.value = neu;
}

function setzeZeitraum(wert: string): void {
  const zahl = Number(wert);
  tage.value = (ZEITRAEUME as readonly number[]).includes(zahl)
    ? (zahl as Zeitraum)
    : 30;
  void laden();
}

function setzeSortierung(wert: string): void {
  const erlaubt: Sortierschluessel[] = ["aufrufe", "eintrag", "fehlerquote", "dauer"];
  schluessel.value = erlaubt.includes(wert as Sortierschluessel)
    ? (wert as Sortierschluessel)
    : "aufrufe";
}

/** Ein Klick auf die Spalte kehrt die Richtung um, wenn sie schon gilt. */
function sortiereNach(neu: Sortierschluessel): void {
  if (schluessel.value === neu) {
    richtung.value = richtung.value === "ab" ? "auf" : "ab";
    return;
  }
  schluessel.value = neu;
  richtung.value = neu === "eintrag" ? "auf" : "ab";
}

async function laden(): Promise<void> {
  zustand.value = laedt();
  const zeitraumJetzt = zeitraum(tage.value, heute_utc());
  try {
    const antwort = await props.client.nutzung(zeitraumJetzt.von, zeitraumJetzt.bis);
    zustand.value = fertig(antwort);
  } catch (fehlerWert) {
    zustand.value = fehler(fehlertext(fehlerWert));
  }
}

async function neuLaden(): Promise<void> {
  laedtNeu.value = true;
  try {
    await laden();
  } finally {
    laedtNeu.value = false;
  }
}

onMounted(laden);
</script>

<template>
  <div class="seite">
    <Seitenkopf
      :titel="ue('Nutzung')"
      :unter="ue('Welche Werkzeuge genutzt werden und welche nicht – als Summe, ohne Gerät und ohne Person.')"
    />

    <div class="werkzeuge">
      <Segmentauswahl
        :wert="String(tage)"
        :moeglichkeiten="zeitOptionen"
        :label="ue('Zeitraum')"
        @waehle="setzeZeitraum"
      />
      <div class="werkzeuge__rechts">
        <Segmentauswahl
          :wert="schluessel"
          :moeglichkeiten="sortierOptionen"
          :label="ue('Sortierung')"
          @waehle="setzeSortierung"
        />
        <WpButton
          :label="ue('Neu laden')"
          :icon="RefreshCw"
          :state="laedtNeu ? 'busy' : 'default'"
          @press="neuLaden"
        />
      </div>
    </div>

    <template v-if="zustand.art === 'laedt'">
      <Leer :titel="ue('Lädt …')" :erklaerung="ue('Die Summen werden geholt.')" />
    </template>

    <template v-else-if="zustand.art === 'fehler'">
      <Karte :titel="ue('Nicht geladen')" :unter="zustand.text">
        <WpButton :label="ue('Neu laden')" :icon="RefreshCw" @press="neuLaden" />
      </Karte>
    </template>

    <template v-else-if="stand && ist_leer(stand)">
      <Leer
        :titel="ue('Noch keine Zahlen')"
        :erklaerung="ue('Clients senden einmal täglich; erste Zahlen ab morgen.')"
      />
    </template>

    <template v-else>
      <Karte
        :titel="ue('Aufrufe')"
        :unter="ue('{0} bis {1} · Summen aller Geräte', stand?.anfang, stand?.ende)"
      >
        <div class="tabelle__rahmen">
          <table class="tabelle">
            <thead>
              <tr>
                <th scope="col">{{ ue('Eintrag') }}</th>
                <th scope="col">{{ ue('Werkzeug') }}</th>
                <th scope="col">
                  <button
                    type="button"
                    class="sortierknopf"
                    :aria-sort="aria_sort('aufrufe')"
                    @click="sortiereNach('aufrufe')"
                  > {{ ue('Aufrufe') }} </button>
                </th>
                <th scope="col">Trend</th>
                <th scope="col">
                  <button
                    type="button"
                    class="sortierknopf"
                    :aria-sort="aria_sort('fehlerquote')"
                    @click="sortiereNach('fehlerquote')"
                  > {{ ue('Fehlerquote') }} </button>
                </th>
                <th scope="col">{{ ue('Dauer') }}</th>
              </tr>
            </thead>
            <tbody>
              <template v-for="gruppe in gruppen" :key="gruppe.eintrag">
                <tr>
                  <th scope="row">
                    <Klappknopf
                      :offen="offen.has(gruppe.eintrag)"
                      :steuert="`nutzung-${gruppe.eintrag}`"
                      @umschalten="umschalten(gruppe.eintrag)"
                    >
                      {{ gruppe.eintrag }}
                    </Klappknopf>
                  </th>
                  <td class="tabelle__leise">
                    {{ gruppe.werkzeuge.length }} {{ ue('Werkzeuge') }} </td>
                  <td>{{ gruppe.aufrufe }}</td>
                  <td />
                  <td>
                    <Status
                      v-if="quote_auffaellig(gruppe.aufrufe, gruppe.fehlerzahl)"
                      ton="fehler"
                      :text="quote_text(gruppe.aufrufe, gruppe.fehlerzahl)"
                    />
                    <span v-else class="tabelle__leise">
                      {{ quote_text(gruppe.aufrufe, gruppe.fehlerzahl) }}
                    </span>
                  </td>
                  <td />
                </tr>
                <template v-if="offen.has(gruppe.eintrag)">
                  <tr
                    v-for="eintrag in gruppe.werkzeuge"
                    :key="`${eintrag.eintrag}-${eintrag.werkzeug}`"
                  >
                    <td />
                    <td>{{ eintrag.werkzeug }}</td>
                    <td>{{ eintrag.aufrufe }}</td>
                    <td>
                      <svg
                        class="trend"
                        viewBox="0 0 48 16"
                        width="48"
                        height="16"
                        role="img"
                        :aria-label="ue('Verlauf über {0} Tage', verlaufsTage)"
                      >
                        <path :d="linie(eintrag)" />
                      </svg>
                    </td>
                    <td>
                      <Status
                        v-if="quote_auffaellig(eintrag.aufrufe, eintrag.fehlerzahl)"
                        ton="fehler"
                        :text="quote_text(eintrag.aufrufe, eintrag.fehlerzahl)"
                      />
                      <span v-else class="tabelle__leise">
                        {{ quote_text(eintrag.aufrufe, eintrag.fehlerzahl) }}
                      </span>
                    </td>
                    <td>
                      <span
                        class="dauer"
                        role="img"
                        :aria-label="ue('Dauer: {0}', stuecke(eintrag)
                          .map((stueck) => `${stueck.name} ${Math.round(stueck.anteil * 100)} %`)
                          .join(', '))"
                      >
                        <span
                          v-for="(stueck, i) in stuecke(eintrag)"
                          :key="stueck.name"
                          class="dauer__stueck"
                          :class="`dauer__stueck--${i}`"
                          :style="{ flexGrow: stueck.anteil }"
                          :title="`${stueck.name}: ${stueck.anzahl}`"
                        />
                      </span>
                    </td>
                  </tr>
                </template>
              </template>
            </tbody>
          </table>
        </div>
        <p class="hinweis"> {{ ue('Die Dauer steht als Klasse, nicht als Median: nur Klassen lassen sich über Geräte hinweg addieren.') }} </p>
      </Karte>

      <Karte
        :titel="ue('Nicht genutzt')"
        :unter="ue('Einträge der Bibliothek ohne einen Aufruf zwischen {0} und {1}', stand?.anfang, stand?.ende)"
      >
        <p v-if="ungenutzt.length === 0" class="hinweis"> {{ ue('Alles aus der Bibliothek wurde im Zeitraum benutzt.') }} </p>
        <ul v-else class="liste">
          <li v-for="eintrag in ungenutzt" :key="eintrag">{{ eintrag }}</li>
        </ul>
      </Karte>

      <Karte :titel="ue('Anteil je Agent')" :unter="ue('Wer die Werkzeuge aufgerufen hat')">
        <p v-if="agenten.length === 0" class="hinweis"> {{ ue('In diesem Zeitraum hat kein Agent etwas aufgerufen.') }} </p>
        <ul v-else class="agenten">
          <li v-for="eintrag in agenten" :key="eintrag.agent" class="agenten__zeile">
            <span class="agenten__name">{{ eintrag.name }}</span>
            <span class="agenten__balken">
              <span
                class="agenten__stueck"
                :style="{ inlineSize: `${(eintrag.anteil * 100).toFixed(1)}%` }"
              />
            </span>
            <span class="agenten__zahl">
              {{ eintrag.aufrufe }} ({{ Math.round(eintrag.anteil * 100) }} %)
            </span>
          </li>
        </ul>
      </Karte>
    </template>

    <p v-if="stand" class="hinweis"> {{ ue('Stand:') }} {{ datum(`${stand.ende}T00:00:00Z`) }} {{ ue('– Clients senden einmal täglich, abgeschlossene Tage.') }} </p>
  </div>
</template>

<style scoped>
.seite {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-4);
}

.werkzeuge {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--wp-space-2);
  flex-wrap: wrap;
}

.werkzeuge__rechts {
  display: flex;
  align-items: flex-end;
  gap: var(--wp-space-2);
  flex-wrap: wrap;
}

.hinweis {
  color: var(--wp-color-text-muted);
  font-size: var(--wp-font-size-sm);
}

.tabelle__rahmen {
  overflow-x: auto;
}

.tabelle__leise {
  color: var(--wp-color-text-muted);
}

.sortierknopf {
  padding: 0;
  background: none;
  border: 0;
  color: inherit;
  font: inherit;
  font-weight: var(--wp-font-weight-semibold);
  cursor: pointer;
}

.trend {
  display: block;
  overflow: visible;
}

.trend path {
  fill: none;
  stroke: var(--wp-color-text-muted);
  stroke-width: var(--wp-size-border);
  vector-effect: non-scaling-stroke;
}

.dauer {
  display: flex;
  gap: var(--wp-space-1);
  width: calc(var(--wp-space-8) * 2);
  height: var(--wp-space-2);
  overflow: hidden;
}

.dauer__stueck {
  display: block;
  height: 100%;
  background: var(--wp-color-text-muted);
}

.dauer__stueck--2,
.dauer__stueck--3,
.dauer__stueck--4 {
  background: var(--wp-color-accent);
}

.liste {
  display: flex;
  flex-wrap: wrap;
  gap: var(--wp-space-2);
  list-style: none;
  padding: 0;
}

.agenten {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-2);
  list-style: none;
  padding: 0;
}

.agenten__zeile {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 2fr auto;
  align-items: center;
  gap: var(--wp-space-2);
}

.agenten__balken {
  display: block;
  height: var(--wp-space-2);
  background: var(--wp-color-bg-sunken);
}

.agenten__stueck {
  display: block;
  height: 100%;
  background: var(--wp-color-accent);
}

.agenten__zahl {
  color: var(--wp-color-text-muted);
  font-size: var(--wp-font-size-sm);
  font-variant-numeric: tabular-nums;
}
</style>

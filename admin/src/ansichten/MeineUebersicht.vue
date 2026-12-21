<script setup lang="ts">
import { ue } from "../sprache";

// Die Mitarbeiter-Übersicht (Aufgabe 24): eigenes Profil, eigene Gruppen,
// eigene zugewiesene Tools. Alles kommt aus `/mir/…` – ein Mitarbeiter sieht
// nie Befehle, Umgebung, Werte oder fremde Benutzer.
//
// Die Ansicht rechnet nichts: was gezeigt wird, steht im Modell (`MeinProfil`,
// `MeinTool`), die Rolle kommt aus der Kontextsicht der Anmeldung.
import { onMounted, shallowRef } from "vue";
import { RefreshCw } from "lucide-vue-next";
import { WpButton } from "@weppelmann/components";

import type { Client } from "../api/client";
import { fehlertext } from "../api/client";
import type { MeinProfil, MeinTool } from "../api/typen";
import Karte from "../bausteine/Karte.vue";
import Leer from "../bausteine/Leer.vue";
import Seitenkopf from "../bausteine/Seitenkopf.vue";
import Status from "../bausteine/Status.vue";
import { anzeige_name } from "../logik/anmeldung";
import { rolle_herkunft_text, rolle_ton, rollen_text } from "../logik/rollen";
import { type Zustand, fehler, fertig, laedt } from "../logik/seite";

interface Daten {
  profil: MeinProfil;
  tools: MeinTool[];
}

const props = defineProps<{ client: Client }>();
const zustand = shallowRef<Zustand<Daten>>(laedt());

async function laden(): Promise<void> {
  zustand.value = laedt();
  try {
    const [profil, tools] = await Promise.all([
      props.client.meinProfil(),
      props.client.meineTools(),
    ]);
    zustand.value = fertig({ profil, tools });
  } catch (fehlerWert) {
    zustand.value = fehler(fehlertext(fehlerWert));
  }
}

onMounted(laden);
</script>

<template>
  <div class="seite">
    <Seitenkopf
      :titel="ue('Übersicht')"
      :unter="ue('Ihr Profil, Ihre Gruppen und die Tools, die Ihnen zugewiesen sind.')"
    />

    <Leer v-if="zustand.art === 'laedt'" :titel="ue('Lädt …')" :erklaerung="ue('Der Server wird gefragt.')" />

    <Karte v-else-if="zustand.art === 'fehler'" :titel="ue('Nicht geladen')" :unter="zustand.text">
      <template #aktionen>
        <WpButton :label="ue('Erneut versuchen')" :icon="RefreshCw" @press="laden" />
      </template>
    </Karte>

    <template v-else>
      <Karte :titel="ue('Profil')" :unter="ue('So sind Sie am Server bekannt.')">
        <dl class="daten">
          <dt>Name</dt>
          <dd>{{ anzeige_name(zustand.daten.profil) }}</dd>
          <dt>{{ ue('Anmeldung') }}</dt>
          <dd>{{ zustand.daten.profil.email ?? zustand.daten.profil.oid }}</dd>
          <dt>{{ ue('Rolle') }}</dt>
          <dd class="daten__rolle">
            <Status
              :ton="rolle_ton(zustand.daten.profil.rolle)"
              :text="rollen_text(zustand.daten.profil.rolle)"
            />
            <span
              v-if="rolle_herkunft_text(zustand.daten.profil) !== ''"
              class="daten__herkunft"
            >
              {{ rolle_herkunft_text(zustand.daten.profil) }}
            </span>
          </dd>
          <dt>{{ ue('Geräte') }}</dt>
          <dd>{{ zustand.daten.profil.geraete }}</dd>
        </dl>
      </Karte>

      <Karte
        :titel="ue('Meine Gruppen')"
        :unter="ue('Diese Gruppen bestimmen, welche Tools Sie bekommen.')"
      >
        <Leer
          v-if="zustand.daten.profil.gruppen.length === 0"
          :titel="ue('Keine Gruppe')"
          :erklaerung="ue('Bitte die Verwaltung um Aufnahme in eine Gruppe.')"
        />
        <ul v-else class="liste">
          <li v-for="gruppe in zustand.daten.profil.gruppen" :key="gruppe.gruppe">
            <span class="liste__titel">{{ gruppe.titel }}</span>
            <span class="liste__hinweis">{{ gruppe.gruppe }}</span>
          </li>
        </ul>
      </Karte>

      <Karte
        :titel="ue('Meine Tools')"
        :unter="ue('Was Ihnen zugewiesen ist. Wie es läuft, steht in Ihrem Client.')"
      >
        <Leer
          v-if="zustand.daten.tools.length === 0"
          :titel="ue('Noch keine Tools')"
          :erklaerung="ue('Sobald Ihre Gruppe einen Satz bekommt, erscheint das Tool hier.')"
        />
        <ul v-else class="liste">
          <li v-for="tool in zustand.daten.tools" :key="tool.id">
            <span class="liste__titel">{{ tool.titel }}</span>
            <span v-if="tool.beschreibung !== ''" class="liste__hinweis">
              {{ tool.beschreibung }}
            </span>
          </li>
        </ul>
      </Karte>
    </template>
  </div>
</template>

<style scoped>
.seite {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-3);
}

.daten {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--wp-space-1) var(--wp-space-3);
}

.daten dt {
  color: var(--wp-color-text-muted);
}

.daten__rolle {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--wp-space-2);
}

.daten__herkunft {
  color: var(--wp-color-text-muted);
}

.liste {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-2);
  list-style: none;
}

.liste li {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.liste__titel {
  color: var(--wp-color-text-default);
  font-weight: var(--wp-font-weight-semibold);
}

.liste__hinweis {
  color: var(--wp-color-text-muted);
}

</style>

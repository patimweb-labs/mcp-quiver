<script setup lang="ts">
import { ue } from "../sprache";

// Meine Geräte (Aufgabe 24): die eigenen Geräte sehen, umbenennen und
// abmelden. Fremde Geräte gibt es hier nicht – der Server antwortet auf eine
// fremde Kennung mit 404, und diese Ansicht fragt nur nach den eigenen.
//
// Umbenennen und Abmelden laufen über `WpDialog` (dieselben Bausteine wie in
// der Verwaltung), damit nichts Halbfertiges in der Liste steht.
import { onMounted, ref, shallowRef } from "vue";
import { LogOut, Pencil, RefreshCw } from "lucide-vue-next";
import { WpButton, WpDialog, WpInput } from "@weppelmann/components";

import type { Client } from "../api/client";
import { ApiFehler, fehlertext } from "../api/client";
import type { MeinGeraet } from "../api/typen";
import Feld from "../bausteine/Feld.vue";
import Karte from "../bausteine/Karte.vue";
import Leer from "../bausteine/Leer.vue";
import Seitenkopf from "../bausteine/Seitenkopf.vue";
import Status from "../bausteine/Status.vue";
import { zeitpunkt } from "../logik/format";
import { bestaetigungsfrage, geraet_hinweis, geraet_lage } from "../logik/meine";
import { type Zustand, fehler, fertig, laedt } from "../logik/seite";

const props = defineProps<{ client: Client }>();
const zustand = shallowRef<Zustand<MeinGeraet[]>>(laedt());
const meldung = ref("");
const fehler_text = ref("");

/** Welcher Dialog ist offen? Höchstens einer. */
type Dialog = { art: "umbenennen"; geraet: MeinGeraet } | { art: "abmelden"; geraet: MeinGeraet } | null;
const dialog = ref<Dialog>(null);
const entwurf = ref("");
const laeuft = ref(false);

async function laden(): Promise<void> {
  zustand.value = laedt();
  try {
    zustand.value = fertig(await props.client.meineGeraete());
  } catch (fehlerWert) {
    zustand.value = fehler(fehlertext(fehlerWert));
  }
}

function umbenennen_oeffnen(geraet: MeinGeraet): void {
  meldung.value = "";
  fehler_text.value = "";
  entwurf.value = geraet.name;
  dialog.value = { art: "umbenennen", geraet };
}

function abmelden_oeffnen(geraet: MeinGeraet): void {
  meldung.value = "";
  fehler_text.value = "";
  dialog.value = { art: "abmelden", geraet };
}

async function speichern(): Promise<void> {
  if (dialog.value?.art !== "umbenennen") return;
  const name = entwurf.value.trim();
  if (name === "") {
    fehler_text.value = ue("Name fehlt");
    return;
  }
  laeuft.value = true;
  fehler_text.value = "";
  try {
    const neu = await props.client.meinGeraetSetzen(dialog.value.geraet.id, name);
    meldung.value = ue("Gerät heißt jetzt {0}.", neu.name);
    dialog.value = null;
    await laden();
  } catch (fehlerWert) {
    fehler_text.value = fehlertext(fehlerWert);
  } finally {
    laeuft.value = false;
  }
}

async function abmelden(): Promise<void> {
  if (dialog.value?.art !== "abmelden") return;
  const geraet = dialog.value.geraet;
  laeuft.value = true;
  fehler_text.value = "";
  try {
    await props.client.meinGeraetAbmelden(geraet.id);
    meldung.value = ue("{0} ist abgemeldet. Das Gerät muss sich neu einbinden.", geraet.name);
    dialog.value = null;
    await laden();
  } catch (fehlerWert) {
    // 404 heißt hier: schon weg. Das ist kein Fehler, den man zeigen müsste –
    // die Liste stimmt gleich wieder.
    if (fehlerWert instanceof ApiFehler && fehlerWert.status === 404) {
      dialog.value = null;
      await laden();
    } else {
      fehler_text.value = fehlertext(fehlerWert);
    }
  } finally {
    laeuft.value = false;
  }
}

onMounted(laden);
</script>

<template>
  <div class="seite">
    <Seitenkopf
      :titel="ue('Meine Geräte')"
      :unter="ue('Geräte, mit denen Sie angemeldet sind. Sie können sie umbenennen oder abmelden.')"
    />

    <p v-if="meldung" class="meldung" role="status">{{ meldung }}</p>

    <Leer v-if="zustand.art === 'laedt'" :titel="ue('Lädt …')" :erklaerung="ue('Der Server wird gefragt.')" />

    <Karte v-else-if="zustand.art === 'fehler'" :titel="ue('Nicht geladen')" :unter="zustand.text">
      <template #aktionen>
        <WpButton :label="ue('Erneut versuchen')" :icon="RefreshCw" @press="laden" />
      </template>
    </Karte>

    <Karte v-else :titel="ue('Angemeldete Geräte')" :unter="ue('{0} Gerät(e)', zustand.daten.length)">
      <Leer
        v-if="zustand.daten.length === 0"
        :titel="ue('Kein Gerät')"
        :erklaerung="ue('Binden Sie den Client auf diesem Rechner ein; danach steht das Gerät hier.')"
      />
      <ul v-else class="geraete">
        <li v-for="geraet in zustand.daten" :key="geraet.id" class="geraet">
          <div class="geraet__kopf">
            <span class="geraet__name">{{ geraet.name }}</span>
            <Status :ton="geraet_lage(geraet).ton" :text="geraet_lage(geraet).text" />
          </div>
          <p class="geraet__hinweis">{{ geraet_hinweis(geraet) }}</p>
          <p class="geraet__hinweis blass"> {{ ue('Kennung') }} {{ geraet.id }}<template v-if="geraet.zuletzt_gesehen"> {{ ue('· zuletzt') }} {{ zeitpunkt(geraet.zuletzt_gesehen) }}</template
            >
          </p>
          <div class="geraet__knoepfe">
            <WpButton :label="ue('Umbenennen')" :icon="Pencil" @press="umbenennen_oeffnen(geraet)" />
            <WpButton
              :label="ue('Abmelden')"
              art="leise"
              :icon="LogOut"
              @press="abmelden_oeffnen(geraet)"
            />
          </div>
        </li>
      </ul>
    </Karte>

    <!-- Umbenennen: derselbe Dialog-Baustein wie in der Verwaltung. -->
    <WpDialog
      :open="dialog?.art === 'umbenennen'"
      :title="ue('Gerät umbenennen')"
      :description="ue('Der Name erscheint in Ihrer Geräteliste und in der Verwaltung.')"
      @update:open="(wert) => (!wert ? (dialog = null) : undefined)"
    >
      <div class="form">
        <Feld beschriftung="Name" :fehler="fehler_text">
          <template #default="{ id }">
            <WpInput
              :id="id"
              :model-value="entwurf"
              :state="fehler_text ? 'invalid' : 'default'"
              @update:model-value="(wert) => (entwurf = wert)"
            />
          </template>
        </Feld>
        <p v-if="fehler_text" class="fehler" role="alert">{{ fehler_text }}</p>
      </div>
      <template #actions>
        <WpButton :label="ue('Abbrechen')" @press="dialog = null" />
        <WpButton
          :label="ue('Speichern')"
          variant="primary"
          :state="laeuft ? 'busy' : 'default'"
          @press="speichern"
        />
      </template>
    </WpDialog>

    <!-- Abmelden: eine Rückfrage, weil das Gerät danach nichts mehr bekommt. -->
    <WpDialog
      :open="dialog?.art === 'abmelden'"
      :title="ue('Gerät abmelden')"
      :description="dialog?.art === 'abmelden' ? bestaetigungsfrage(dialog.geraet) : ''"
      @update:open="(wert) => (!wert ? (dialog = null) : undefined)"
    >
      <p v-if="fehler_text" class="fehler" role="alert">{{ fehler_text }}</p>
      <template #actions>
        <WpButton :label="ue('Abbrechen')" @press="dialog = null" />
        <WpButton
          :label="ue('Abmelden')"
          variant="primary"
          :state="laeuft ? 'busy' : 'default'"
          @press="abmelden"
        />
      </template>
    </WpDialog>
  </div>
</template>

<style scoped>
.seite {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-3);
}

.meldung {
  color: var(--wp-color-text-default);
}

.geraete {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-3);
  list-style: none;
}

.geraet {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-1);
  padding: var(--wp-space-3);
  background: var(--wp-color-bg-raised);
  border: var(--wp-size-border) solid var(--wp-color-border-subtle);
}

.geraet__kopf {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--wp-space-2);
}

.geraet__name {
  font-weight: var(--wp-font-weight-semibold);
}

.geraet__hinweis {
  color: var(--wp-color-text-muted);
}

.geraet__knoepfe {
  display: flex;
  flex-wrap: wrap;
  gap: var(--wp-space-2);
  padding-top: var(--wp-space-1);
}

.form {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-1);
}

.fehler {
  color: var(--wp-color-status-error);
}

</style>

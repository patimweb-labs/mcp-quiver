<script setup lang="ts">
import { ue } from "../sprache";

// Eine Gruppe: Titel und die Sätze, die ihre Geräte bekommen. Stammt sie aus
// Entra ID (Aufgabe 23), ist ihre Kennung die Objekt-Id und nicht änderbar;
// Titel und Sätze gehören dem Admin.
import { computed, ref, watch } from "vue";
import { WpButton, WpDialog, WpInput } from "@weppelmann/components";
import { tief_kopie } from "../logik/kopie";

import { ApiFehler, fehlertext, type Client } from "../api/client";
import type { Gruppe, Rolle, Satz } from "../api/typen";
import type { ListOption } from "@weppelmann/components";
import Auswahl from "../bausteine/Auswahl.vue";
import Feld from "../bausteine/Feld.vue";
import Mehrfachauswahl from "../bausteine/Mehrfachauswahl.vue";
import Mitglieder from "./Mitglieder.vue";
import { ist_entra_gruppe, ohne_satz } from "../logik/ausweis";
import { ROLLEN, rollen_text } from "../logik/rollen";
import {
  gruppe_pruefen,
  gruppe_saeubern,
  neue_gruppe,
  saetze_sortiert,
} from "../logik/satz";

const props = defineProps<{
  offen: boolean;
  gruppe: Gruppe | null;
  neu: boolean;
  satze: Satz[];
  client: Client;
}>();

const emit = defineEmits<{
  "update:offen": [boolean];
  neuladen: [];
  gespeichert: [Gruppe];
}>();

const entwurf = ref<Gruppe>(neue_gruppe());
const fehler = ref<Record<string, string>>({});
const speicherfehler = ref("");
const konflikt = ref(false);
const speichert = ref(false);

// ---------------------------------------------------------------- Rolle (24)
//
// Die Rolle gilt für **alle** Mitglieder, deshalb geht sie nicht mit dem
// normalen Speichern (der Server lehnt das mit 409 ab), sondern über eine
// eigene Rückfrage mit der Zahl der Betroffenen.

/** Der Wert der Auswahl, wenn die Gruppe keine Rolle vergibt. */
const OHNE_ROLLE = "keine";

const rollenWahl = ref<string>(OHNE_ROLLE);
/** Steht hier eine Zahl, ist die Rückfrage offen. */
const rolleFrage = ref<number | null>(null);
const rolleFehler = ref("");
const rolleMeldung = ref("");
const rolleBusy = ref(false);

const rollenOptionen: ListOption[] = [
  {
    value: OHNE_ROLLE,
    label: ue("Keine Rolle"),
    hint: ue("Diese Gruppe vergibt keine Rolle."),
  },
  // Root fehlt bewusst: der Notzugang kommt nie über eine Mitgliedschaft.
  ...ROLLEN.filter((eintrag) => !eintrag.fest).map((eintrag) => ({
    value: eintrag.wert,
    label: eintrag.titel,
    hint: eintrag.unter,
  })),
];

function rolle_aus(wert: string): Rolle | null {
  return wert === OHNE_ROLLE ? null : (wert as Rolle);
}

const rolleGleich = computed(
  () => rolle_aus(rollenWahl.value) === (entwurf.value.rolle ?? null),
);

const rolleFrageText = computed(() => {
  const rolle = rolle_aus(rollenWahl.value);
  const name = rolle ? rollen_text(rolle) : ue("keine Rolle");
  return ue("Die Rolle „{0}“ gilt für {1} Benutzer dieser Gruppe. Jetzt setzen?", name, rolleFrage.value ?? 0);
});

async function rolle_uebernehmen(): Promise<void> {
  if (rolleGleich.value || props.neu) return;
  rolleFehler.value = "";
  rolleMeldung.value = "";
  rolleBusy.value = true;
  try {
    const mitglieder = await props.client.gruppeMitglieder(entwurf.value.id);
    if (mitglieder.length === 0) {
      // Niemand betroffen: keine Rückfrage nötig.
      await rolle_setzen(true);
      return;
    }
    rolleFrage.value = mitglieder.length;
  } catch (fehlerWert) {
    rolleFehler.value = fehlertext(fehlerWert);
  } finally {
    rolleBusy.value = false;
  }
}

async function rolle_setzen(bestaetigt: boolean): Promise<void> {
  rolleBusy.value = true;
  rolleFehler.value = "";
  try {
    const neu = await props.client.gruppeRolleSetzen(
      entwurf.value.id,
      rolle_aus(rollenWahl.value),
      bestaetigt,
    );
    entwurf.value = tief_kopie(neu);
    rollenWahl.value = neu.rolle ?? OHNE_ROLLE;
    rolleFrage.value = null;
    rolleMeldung.value = neu.rolle
      ? ue("Rolle {0} gilt jetzt für diese Gruppe.", rollen_text(neu.rolle))
      : ue("Diese Gruppe vergibt keine Rolle mehr.");
    emit("gespeichert", neu);
  } catch (fehlerWert) {
    rolleFehler.value = fehlertext(fehlerWert);
    rolleFrage.value = null;
  } finally {
    rolleBusy.value = false;
  }
}

watch(
  () => props.offen,
  (offen) => {
    if (!offen) return;
    entwurf.value = props.gruppe
      ? tief_kopie(props.gruppe)
      : neue_gruppe();
    fehler.value = {};
    speicherfehler.value = "";
    konflikt.value = false;
    rollenWahl.value = entwurf.value.rolle ?? OHNE_ROLLE;
    rolleFrage.value = null;
    rolleFehler.value = "";
    rolleMeldung.value = "";
  },
  { immediate: true },
);

const satzOptionen = computed(() =>
  saetze_sortiert(props.satze).map((satz) => ({
    value: satz.id,
    label: satz.titel,
    hint: ue("{0} · Priorität {1}", satz.id, satz.prioritaet),
  })),
);

async function speichern(): Promise<void> {
  const sauber = gruppe_saeubern(entwurf.value);
  // Die Rolle hat ihren eigenen Weg (unten): sie gilt für alle Mitglieder und
  // braucht eine Rückfrage mit der Zahl der Betroffenen.
  sauber.rolle = props.gruppe?.rolle ?? null;
  fehler.value = gruppe_pruefen(sauber);
  if (Object.keys(fehler.value).length > 0) return;

  speichert.value = true;
  speicherfehler.value = "";
  try {
    const gespeichert = await props.client.gruppeSetzen(sauber);
    emit("gespeichert", gespeichert);
    emit("update:offen", false);
  } catch (fehlerWert) {
    konflikt.value = fehlerWert instanceof ApiFehler && fehlerWert.status === 409;
    speicherfehler.value = konflikt.value
      ? ue("Inzwischen geändert – bitte neu laden.")
      : fehlertext(fehlerWert);
  } finally {
    speichert.value = false;
  }
}

/** Nach einem 409: die Liste neu holen und den Dialog schließen. */
function neu_laden(): void {
  emit("neuladen");
  emit("update:offen", false);
}
</script>

<template>
  <WpDialog
    :open="offen"
    :title="neu ? ue('Neue Gruppe') : ue('Gruppe bearbeiten')"
    :description="ue('Geräte in dieser Gruppe bekommen die zugewiesenen Sätze.')"
    @update:open="(wert) => emit('update:offen', wert)"
  >
    <div class="form">
      <Feld :beschriftung="ue('Kennung')" :fehler="fehler.id">
        <template #default="{ id }">
          <WpInput
            :id="id"
            :model-value="entwurf.id"
            :state="
              !neu && entwurf.entra.length > 0
                ? 'disabled'
                : fehler.id
                  ? 'invalid'
                  : 'default'
            "
            placeholder="team-entwicklung"
            @update:model-value="(wert) => (entwurf.id = wert)"
          />
        </template>
      </Feld>

      <Feld :beschriftung="ue('Titel')" :fehler="fehler.titel">
        <template #default="{ id }">
          <WpInput
            :id="id"
            :model-value="entwurf.titel"
            :state="fehler.titel ? 'invalid' : 'default'"
            :placeholder="ue('Entwicklung')"
            @update:model-value="(wert) => (entwurf.titel = wert)"
          />
        </template>
      </Feld>

      <p v-if="!neu && ist_entra_gruppe(entwurf)" class="hinweis"> {{ ue('Diese Gruppe stammt aus Entra ID. Kennung und Mitglieder pflegt Entra; Titel und Sätze gehören Ihnen.') }} </p>

      <div class="auswahl">
        <Mehrfachauswahl
          :model-value="entwurf.saetze"
          :options="satzOptionen"
          :label="ue('Sätze')"
          :placeholder="ue('Sätze auswählen …')"
          @update:model-value="(werte) => (entwurf.saetze = werte)"
        />
        <p class="hinweis">{{ ue('Mehrfachauswahl; die Reihenfolge folgt der Priorität.') }}</p>
        <p v-if="ohne_satz(entwurf)" class="hinweis"> {{ ue('Noch kein Satz – diese Gruppe gibt noch keine Tools.') }} </p>
      </div>

      <!-- Rolle: gilt für alle Mitglieder, deshalb eigener Weg mit Rückfrage. -->
      <div v-if="!neu" class="auswahl">
        <Auswahl
          :model-value="rollenWahl"
          :options="rollenOptionen"
          :label="ue('Rolle dieser Gruppe')"
          @update:model-value="(wert) => (rollenWahl = wert ?? OHNE_ROLLE)"
        />
        <p class="hinweis"> {{ ue('Die höchste Rolle gilt: bei mehreren Gruppen die stärkste. Die Herkunft steht im Kopf der Verwaltung und beim Benutzer.') }} </p>
        <div class="rolle__zeile">
          <WpButton
            :label="ue('Rolle übernehmen')"
            :state="rolleBusy ? 'busy' : rolleGleich ? 'disabled' : 'default'"
            @press="rolle_uebernehmen"
          />
          <p v-if="rolleMeldung" class="hinweis" role="status">{{ rolleMeldung }}</p>
        </div>
        <p v-if="rolleFehler" class="fehler" role="alert">{{ rolleFehler }}</p>
      </div>

      <p v-if="speicherfehler" class="fehler" role="alert">{{ speicherfehler }}</p>
    </div>

    <!-- Mitglieder: gehört dem Benutzer, wird sofort gespeichert (Aufgabe 33). -->
    <Mitglieder v-if="!neu && gruppe" :gruppe="entwurf" :client="client" />

    <template #actions>
      <WpButton v-if="konflikt" :label="ue('Neu laden')" @press="neu_laden" />
      <WpButton :label="ue('Abbrechen')" @press="emit('update:offen', false)" />
      <WpButton
        :label="ue('Speichern')"
        variant="primary"
        :state="speichert ? 'busy' : 'default'"
        @press="speichern"
      />
    </template>
  </WpDialog>

  <!-- Die Rückfrage: eine Rolle gilt für alle, die Zahl steht dabei. -->
  <WpDialog
    :open="rolleFrage !== null"
    :title="ue('Rolle für die Gruppe setzen')"
    :description="rolleFrageText"
    @update:open="(wert) => (!wert ? (rolleFrage = null) : undefined)"
  >
    <p class="hinweis"> {{ ue('Die Rolle wirkt sofort für alle Mitglieder; eine stärkere Rolle am Benutzer bleibt daneben bestehen.') }} </p>
    <template #actions>
      <WpButton :label="ue('Abbrechen')" @press="rolleFrage = null" />
      <WpButton
        :label="ue('Trotzdem setzen')"
        variant="primary"
        :state="rolleBusy ? 'busy' : 'default'"
        @press="rolle_setzen(true)"
      />
    </template>
  </WpDialog>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-1);
  max-height: calc(var(--wp-space-8) * 9);
  overflow-y: auto;
  padding-right: var(--wp-space-1);
}

.rolle__zeile {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--wp-space-2);
}

.auswahl {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-1);
  padding-block: var(--wp-space-1);
}

.hinweis {
  color: var(--wp-color-text-faint);
  font-size: var(--wp-font-size-sm);
}

.fehler {
  color: var(--wp-color-status-error);
  font-size: var(--wp-font-size-sm);
}
</style>

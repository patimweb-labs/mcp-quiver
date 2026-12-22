<script setup lang="ts">
import { ue, sprache } from "../sprache";

// Eine Geräteanmeldung bestätigen (Aufgabe 40): Gruppe wählen, bestätigen.
//
// Derselbe Baustein wie beim Code-Anlegen: Gruppenauswahl, dann die Tat. Der
// Code steht daneben, damit der Admin vergleichen kann, was das Gerät zeigt.
import { computed, ref, watch } from "vue";
import { WpButton, WpDialog } from "@weppelmann/components";

import { fehlertext, type Client } from "../api/client";
import type { FreigabeAnfrage, Gruppe, GruppeId } from "../api/typen";
import Mehrfachauswahl from "../bausteine/Mehrfachauswahl.vue";
import { herkunft_zeile } from "../logik/anfragen";
import { zeitpunkt } from "../logik/format";

const props = defineProps<{
  anfrage: FreigabeAnfrage | null;
  gruppen: Gruppe[];
  client: Client;
}>();

const emit = defineEmits<{ fertig: [string]; schliessen: [] }>();

const gewaehlt = ref<GruppeId[]>([]);
const laedt = ref(false);
const fehler = ref("");

watch(
  () => props.anfrage?.id,
  () => {
    gewaehlt.value = [];
    fehler.value = "";
  },
);

const offen = computed(() => props.anfrage !== null);

const gruppenOptionen = computed(() =>
  [...props.gruppen]
    .sort((a, b) => a.titel.localeCompare(b.titel, sprache.value, { sensitivity: "base" }))
    .map((gruppe) => ({
      value: gruppe.id,
      label: gruppe.titel,
      hint: gruppe.id,
    })),
);

const gruppenNamen = computed(() => {
  const nach = new Map(props.gruppen.map((gruppe) => [gruppe.id, gruppe.titel]));
  return gewaehlt.value.map((id) => nach.get(id) ?? id).join(", ");
});

async function bestaetigen(): Promise<void> {
  const anfrage = props.anfrage;
  if (!anfrage) return;
  laedt.value = true;
  fehler.value = "";
  try {
    await props.client.freigabeBestaetigen(anfrage.id, [...gewaehlt.value]);
    emit(
      "fertig",
      ue("Anfrage {0} bestätigt: {1} meldet sich an.", anfrage.user_code, anfrage.geraet_name),
    );
  } catch (fehlerWert) {
    fehler.value = fehlertext(fehlerWert);
  } finally {
    laedt.value = false;
  }
}
</script>

<template>
  <WpDialog
    :open="offen"
    :title="ue('Anmeldung bestätigen')"
    :description="ue('Vergleiche den Code mit dem, was das Gerät zeigt. Das Gerät kommt in die gewählten Gruppen.')"
    @update:open="(wert) => (!wert ? emit('schliessen') : undefined)"
  >
    <div v-if="anfrage" class="anfrage">
      <p class="anfrage__code">{{ anfrage.user_code }}</p>
      <p class="anfrage__geraet">{{ anfrage.geraet_name }}</p>
      <p class="blass">{{ herkunft_zeile(anfrage) }}</p>
      <p class="blass mono">{{ anfrage.ip }} · {{ zeitpunkt(anfrage.erstellt) }}</p>
    </div>

    <div class="auswahl">
      <Mehrfachauswahl
        :model-value="gewaehlt"
        :options="gruppenOptionen"
        :label="ue('Gruppen')"
        :placeholder="ue('Gruppen auswählen …')"
        @update:model-value="(werte) => (gewaehlt = werte)"
      />
      <p class="hinweis">{{ ue('Mehrfachauswahl.') }}</p>
      <p v-if="gruppenNamen" class="blass">{{ ue('Gruppen:') }} {{ gruppenNamen }}</p>
      <p v-else class="blass">{{ ue('Ohne Gruppen: das Gerät bekommt zunächst nichts.') }}</p>
    </div>

    <p v-if="fehler" class="fehler" role="alert">{{ fehler }}</p>

    <template #actions>
      <WpButton :label="ue('Abbrechen')" @press="emit('schliessen')" />
      <WpButton
        :label="ue('Bestätigen')"
        variant="primary"
        :state="laedt ? 'busy' : 'default'"
        @press="bestaetigen"
      />
    </template>
  </WpDialog>
</template>

<style scoped>
.anfrage {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-1);
  padding: var(--wp-space-4);
  background: var(--wp-color-bg-input);
  border: var(--wp-size-border) solid var(--wp-color-border-strong);
}

.anfrage__code {
  font-family: var(--wp-font-family-mono);
  font-size: var(--wp-font-size-2xl);
  line-height: var(--wp-font-line-tight);
  overflow-wrap: anywhere;
}

.anfrage__geraet {
  font-size: var(--wp-font-size-md);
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

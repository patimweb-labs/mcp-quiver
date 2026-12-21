<script setup lang="ts">
import { ue, sprache } from "../sprache";

// Ein Gerät ändern: Name, Gruppen. Sperren ist eine eigene Handlung auf der
// Geräteseite, damit man sie nicht aus Versehen mit einem Speichern umdreht.
import { computed, ref, watch } from "vue";
import {
  WpButton,
  WpDialog,
  WpInput,
} from "@weppelmann/components";

import { ApiFehler, fehlertext, type Client } from "../api/client";
import type { GeraetStand, Gruppe, GruppeId } from "../api/typen";
import Feld from "../bausteine/Feld.vue";
import Mehrfachauswahl from "../bausteine/Mehrfachauswahl.vue";

const props = defineProps<{
  offen: boolean;
  stand: GeraetStand | null;
  gruppen: Gruppe[];
  client: Client;
}>();

const emit = defineEmits<{
  "update:offen": [boolean];
  neuladen: [];
  gespeichert: [GeraetStand];
}>();

const name = ref("");
const gewaehlt = ref<GruppeId[]>([]);
const speichert = ref(false);
const speicherfehler = ref("");
const konflikt = ref(false);

watch(
  () => props.offen,
  (offen) => {
    if (!offen) return;
    name.value = props.stand?.geraet.name ?? "";
    gewaehlt.value = [...(props.stand?.geraet.gruppen ?? [])];
    speicherfehler.value = "";
    konflikt.value = false;
  },
  { immediate: true },
);

const gruppenOptionen = computed(() =>
  [...props.gruppen]
    .sort((a, b) => a.titel.localeCompare(b.titel, sprache.value, { sensitivity: "base" }))
    .map((gruppe) => ({
      value: gruppe.id,
      label: gruppe.titel,
      hint: gruppe.id,
    })),
);

async function speichern(): Promise<void> {
  if (!props.stand) return;
  speichert.value = true;
  speicherfehler.value = "";
  try {
    const gespeichert = await props.client.geraetSetzen(props.stand.geraet.id, {
      name: name.value.trim(),
      gruppen: gewaehlt.value,
      gesperrt: props.stand.geraet.gesperrt,
    });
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
    :title="ue('Gerät ändern')"
    :description="
      stand
        ? `${stand.geraet.id} · ${stand.geraet.name || ue('ohne Namen')}`
        : ''
    "
    @update:open="(wert) => emit('update:offen', wert)"
  >
    <div class="form">
      <Feld beschriftung="Name" :hinweis="ue('Der Anzeigename, z. B. der Rechnername.')">
        <template #default="{ id }">
          <WpInput
            :id="id"
            :model-value="name"
            @update:model-value="(wert) => (name = wert)"
          />
        </template>
      </Feld>

      <div class="auswahl">
        <Mehrfachauswahl
          :model-value="gewaehlt"
          :options="gruppenOptionen"
          :label="ue('Gruppen')"
          :placeholder="ue('Gruppen auswählen …')"
          @update:model-value="(werte) => (gewaehlt = werte)"
        />
        <p class="hinweis">{{ ue('Mehrfachauswahl.') }}</p>
      </div>

      <p v-if="speicherfehler" class="fehler" role="alert">{{ speicherfehler }}</p>
    </div>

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
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-1);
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

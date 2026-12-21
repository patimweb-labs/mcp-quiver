<script setup lang="ts">
import { ue } from "../sprache";

// „Kein Zugriff“ (Aufgabe 24): eine direkte Adresse ohne das nötige Recht.
//
// Die Seite entscheidet nichts und verrät nichts über das, was dort steht –
// sie nennt nur, was fehlt und wohin es zurückgeht.
import { ArrowLeft } from "lucide-vue-next";
import { WpButton } from "@weppelmann/components";

import Karte from "../bausteine/Karte.vue";
import Seitenkopf from "../bausteine/Seitenkopf.vue";

defineProps<{
  /** Was auf der Adresse liegt, aber nicht erlaubt ist (Anzeigename). */
  seite: string;
}>();

const emit = defineEmits<{ zurueck: [] }>();
</script>

<template>
  <div class="seite">
    <Seitenkopf
      :titel="ue('Kein Zugriff')"
      :unter="ue('Diese Seite gehört nicht zu Ihrer Rolle.')"
    />
    <Karte :titel="seite" :unter="ue('Für Ihre Rolle nicht vorgesehen.')">
      <p class="text"> {{ ue('Ihre Rolle darf diese Seite nicht öffnen. Wenn Sie sie brauchen, bitten Sie die Verwaltung um eine andere Rolle.') }} </p>
      <template #aktionen>
        <WpButton
          :label="ue('Zurück zur Übersicht')"
          :icon="ArrowLeft"
          @press="emit('zurueck')"
        />
      </template>
    </Karte>
  </div>
</template>

<style scoped>
.seite {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-3);
}

.text {
  color: var(--wp-color-text-muted);
}
</style>

<script setup lang="ts">
import { WpButton } from "@weppelmann/components";
import { sprache, waehleSprache } from "../sprache";

const ziel = { de: "en", en: "de" } as const;
const namen = { de: "Deutsch", en: "English" };
</script>

<template>
  <WpButton
    :label="ziel[sprache].toUpperCase()"
    :aria-label="namen[ziel[sprache]]"
    :title="namen[ziel[sprache]]"
    size="sm"
    @press="waehleSprache(ziel[sprache])"
  />
</template>

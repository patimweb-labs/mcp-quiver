<script setup lang="ts">
import { ue, sprache } from "../sprache";

// Geräte: Tabelle mit aufklappbarem Stand je Gerät, Gruppen ändern, sperren,
// entfernen und ein neues Gerät über einen Einmal-Code einbinden.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import {
  KeyRound,
  Lock,
  LockOpen,
  RefreshCw,
  Trash2,
  Users,
} from "lucide-vue-next";
import { WpButton, WpDialog } from "@weppelmann/components";
import { tief_kopie } from "../logik/kopie";

import { fehlertext, anmeldearten, type Client } from "../api/client";
import type {
  Eintrag,
  FreigabeAnfrage,
  GeraetStand,
  Gruppe,
  Satz,
  UpdateStand,
} from "../api/typen";
import Karte from "../bausteine/Karte.vue";
import Segmentauswahl from "../bausteine/Segmentauswahl.vue";
import Status from "../bausteine/Status.vue";
import Klappknopf from "../bausteine/Klappknopf.vue";
import Leer from "../bausteine/Leer.vue";
import Seitenkopf from "../bausteine/Seitenkopf.vue";
import {
  besitzer_hinweis,
  besitzer_text,
  geraet_name,
  type GeraeteZiel,
  zuweisungen,
  gruppen_namen,
  revision_kurz,
  stand_text,
  stand_ton,
  wird_aktualisiert,
  zustand_eintraege,
  zustand_text,
  zustand_ton,
} from "../logik/geraet";
import { zeitpunkt } from "../logik/format";
import { neueste_version, veraltet } from "../logik/update";
import { type Zustand, fehler, fertig, laedt } from "../logik/seite";
import { herkunft_zeile, offene_anfragen, restzeit } from "../logik/anfragen";
import AnfrageDialog from "./AnfrageDialog.vue";
import EinbindenDialog from "./EinbindenDialog.vue";
import GeraetDialog from "./GeraetDialog.vue";

const props = defineProps<{ client: Client; ziel?: GeraeteZiel }>();

interface Daten {
  geraete: GeraetStand[];
  gruppen: Gruppe[];
  saetze: Satz[] | null;
  titel: Map<string, string>;
  /** Ist Entra eingerichtet? Dann gibt es keine Einmal-Codes. */
  entra: boolean;
  /** Stand der Update-Prüfung (Aufgabe 34); `null`, wenn nicht abrufbar. */
  updates: UpdateStand | null;
  /** Offene Geräteanmeldungen (Aufgabe 40); leer, wenn es den Weg nicht gibt. */
  anfragen: FreigabeAnfrage[];
}

const zustand = shallowRef<Zustand<Daten>>(laedt());
const geraeteFilter = ref(props.ziel?.art === "geraet" ? props.ziel.id : undefined);
const offen = ref<string | null>(geraeteFilter.value ?? null);
const sichtbar = computed(() => {
  if (zustand.value.art !== "fertig") return [];
  const alle = zustand.value.daten.geraete;
  return geraeteFilter.value ? alle.filter(s => s.geraet.id === geraeteFilter.value) : alle;
});
const meldung = ref("");
const aktionsfehler = ref("");

const einbindenOffen = ref(false);
const geraetDialogOffen = ref(false);
const bearbeitet = shallowRef<GeraetStand | null>(null);
const sperrt = ref<string | null>(null);

const zuLoeschen = shallowRef<GeraetStand | null>(null);
const loeschfehler = ref("");
const loescht = ref(false);

/** Welcher Bereich gezeigt wird (Aufgabe 40: Geräte und Anfragen). */
const bereich = ref<"geraete" | "anfragen">(props.ziel?.art === "anfragen" ? "anfragen" : "geraete");
/** Die Anfrage, die gerade bestätigt wird. */
const zuBestaetigen = shallowRef<FreigabeAnfrage | null>(null);
/** Die Anfrage, die gerade abgelehnt wird (mit Rückfrage). */
const zuAblehnen = shallowRef<FreigabeAnfrage | null>(null);
const lehntAb = ref(false);

/** Alle fünf Sekunden die Anfragen nachladen (Live-Aktualisierung). */
let takt: ReturnType<typeof setInterval> | null = null;

const gruppenListe = computed(() =>
  zustand.value.art === "fertig" ? zustand.value.daten.gruppen : [],
);

/** Einmal-Codes gibt es nur, solange kein Entra eingerichtet ist (ADR 0002). */
const codesMoeglich = computed(
  () => zustand.value.art === "fertig" && !zustand.value.daten.entra,
);

/** Mit Entra meldet sich der Benutzer selbst am Gerät an. */
const entraAktiv = computed(
  () => zustand.value.art === "fertig" && zustand.value.daten.entra,
);

/** Ohne Entra gibt es den Freigabe-Weg – und damit den Reiter „Anfragen“. */
const anfragenMoeglich = computed(
  () => zustand.value.art === "fertig" && !zustand.value.daten.entra,
);

const offene = computed(() =>
  zustand.value.art === "fertig"
    ? offene_anfragen(zustand.value.daten.anfragen)
    : [],
);

const bereiche = computed(() =>
  anfragenMoeglich.value
    ? [
        { wert: "geraete", name: ue("Geräte") },
        { wert: "anfragen", name: ue("Anfragen ({0})", offene.value.length) },
      ]
    : [],
);

async function laden(): Promise<void> {
  zustand.value = laedt();
  try {
    const [geraete, gruppen, eintraege, arten, updates, anfragen, saetze] =
      await Promise.all([
        props.client.geraete(),
        props.client.gruppen(),
        props.client.eintraege(),
        anmeldearten(),
        props.client.updates().catch(() => null),
        // Ein Server mit Entra kennt den Weg nicht (404): dann gibt es keine
        // Anfragen und keinen Reiter.
        props.client.freigabeAnfragen().catch(() => []),
        props.client.saetze().catch(() => null),
      ]);
    zustand.value = fertig({
      geraete: [...geraete].sort((a, b) =>
        geraet_name(a).localeCompare(geraet_name(b), sprache.value, {
          sensitivity: "base",
        }),
      ),
      gruppen,
      saetze,
      titel: titel_map(eintraege),
      entra: arten.entra,
      updates,
      anfragen,
    });
  } catch (fehlerWert) {
    zustand.value = fehler(fehlertext(fehlerWert));
  }
}

function titel_map(eintraege: Eintrag[]): Map<string, string> {
  return new Map(eintraege.map((eintrag) => [eintrag.id, eintrag.titel]));
}

function umschalten(id: string): void {
  offen.value = offen.value === id ? null : id;
}

function gruppen_anzeige(stand: GeraetStand): string {
  if (zustand.value.art !== "fertig") return "—";
  const namen = gruppen_namen(
    stand.geraet.gruppen,
    zustand.value.daten.gruppen,
  );
  return namen.length > 0 ? namen.join(", ") : "—";
}

function titel(id: string): string {
  if (zustand.value.art !== "fertig") return id;
  return zustand.value.daten.titel.get(id) ?? id;
}

/** Ist der Client dieses Geräts älter als die neueste bekannte Version? */
function client_veraltet(stand: GeraetStand): boolean {
  if (zustand.value.art !== "fertig") return false;
  return veraltet(
    stand.meldung?.client_version,
    zustand.value.daten.updates,
  );
}

/** Die neueste bekannte Version, für den Tooltip. */
function neueste(): string {
  if (zustand.value.art !== "fertig") return "";
  return neueste_version(zustand.value.daten.updates);
}

function revisionen(stand: GeraetStand): string {
  const gemeldet = stand.meldung
    ? revision_kurz(stand.meldung.revision)
    : "—";
  return ue("Soll {0} · gemeldet {1}", revision_kurz(stand.soll_revision), gemeldet);
}

function bearbeiten(stand: GeraetStand): void {
  aktionsfehler.value = "";
  bearbeitet.value = tief_kopie(stand);
  geraetDialogOffen.value = true;
}

async function gespeichert(stand: GeraetStand): Promise<void> {
  meldung.value = ue("Gerät {0} gespeichert.", stand.geraet.name || stand.geraet.id);
  await laden();
}

async function sperren(stand: GeraetStand): Promise<void> {
  sperrt.value = stand.geraet.id;
  aktionsfehler.value = "";
  try {
    await props.client.geraetSetzen(stand.geraet.id, {
      name: stand.geraet.name,
      gruppen: stand.geraet.gruppen,
      gesperrt: !stand.geraet.gesperrt,
    });
    meldung.value = stand.geraet.gesperrt
      ? ue("Gerät {0} entsperrt.", stand.geraet.id)
      : ue("Gerät {0} gesperrt.", stand.geraet.id);
    await laden();
  } catch (fehlerWert) {
    aktionsfehler.value = fehlertext(fehlerWert);
  } finally {
    sperrt.value = null;
  }
}

async function entfernen(): Promise<void> {
  const ziel = zuLoeschen.value;
  if (!ziel) return;
  loescht.value = true;
  loeschfehler.value = "";
  try {
    await props.client.geraetLoeschen(ziel.geraet.id);
    zuLoeschen.value = null;
    geraeteFilter.value = undefined;
    offen.value = null;
    meldung.value = ue("Gerät {0} entfernt.", ziel.geraet.id);
    await laden();
  } catch (fehlerWert) {
    loeschfehler.value = fehlertext(fehlerWert);
  } finally {
    loescht.value = false;
  }
}

function schliesseLoeschen(): void {
  zuLoeschen.value = null;
}

/** Nur die Anfragen nachladen – die Geräteliste bleibt, wie sie ist. */
async function anfragen_laden(): Promise<void> {
  if (zustand.value.art !== "fertig") return;
  try {
    const anfragen = await props.client.freigabeAnfragen();
    if (zustand.value.art === "fertig") {
      zustand.value = fertig({ ...zustand.value.daten, anfragen });
    }
  } catch {
    // Ein Fehler beim Nachladen darf die Seite nicht leeren: die nächste
    // Runde versucht es erneut.
  }
}

function anfrage_bestaetigt(text: string): void {
  zuBestaetigen.value = null;
  meldung.value = text;
  void anfragen_laden();
}

async function ablehnen(): Promise<void> {
  const anfrage = zuAblehnen.value;
  if (!anfrage) return;
  lehntAb.value = true;
  aktionsfehler.value = "";
  try {
    await props.client.freigabeAblehnen(anfrage.id);
    zuAblehnen.value = null;
    meldung.value = ue("Anfrage {0} abgelehnt.", anfrage.user_code);
    await anfragen_laden();
  } catch (fehlerWert) {
    aktionsfehler.value = fehlertext(fehlerWert);
  } finally {
    lehntAb.value = false;
  }
}

/** Der Countdown in der Liste; ohne gültige Zeit steht dort ein Strich. */
function frist(anfrage: FreigabeAnfrage): string {
  return restzeit(anfrage.ablauf, new Date()) ?? "abgelaufen";
}

onMounted(() => {
  void laden();
  takt = setInterval(() => void anfragen_laden(), 5000);
});

onBeforeUnmount(() => {
  if (takt !== null) clearInterval(takt);
  takt = null;
});
</script>

<template>
  <div class="seite">
    <Seitenkopf
      :titel="ue('Geräte')"
      :unter="
        entraAktiv
          ? ue('Stand je Gerät, Gruppen und Besitzer.')
          : ue('Stand je Gerät, Gruppen und Zugang über Einmal-Codes.')
      "
    />

    <p v-if="meldung" class="meldung" role="status">
      <Status ton="gut" :text="meldung" />
    </p>
    <p v-if="aktionsfehler" class="fehler" role="alert">{{ aktionsfehler }}</p>

    <!-- Aufgabe 40: ohne Entra gibt es zwei Wege – Einmal-Code und Anfrage. -->
    <Segmentauswahl
      v-if="anfragenMoeglich"
      :wert="bereich"
      :moeglichkeiten="bereiche"
      :label="ue('Bereich')"
      @waehle="(wert) => (bereich = wert === 'anfragen' ? 'anfragen' : 'geraete')"
    />

    <template v-if="bereich === 'anfragen' && anfragenMoeglich">
      <Karte
        :titel="ue('Offene Anfragen')"
        :unter="ue('Ein Gerät fragt eine Anmeldung an; vergleiche den Code mit dem, was das Gerät zeigt, und bestätige mit den Gruppen.')"
      >
        <Leer
          v-if="offene.length === 0"
          :titel="ue('Keine offenen Anfragen')"
          :erklaerung="ue('Sobald ein Gerät „Anmeldung beim Admin anfragen“ wählt, steht es hier (höchstens zehn Minuten).')"
        />
        <div v-else class="tabelle__rahmen">
          <table class="tabelle">
            <thead>
              <tr>
                <th scope="col">Code</th>
                <th scope="col">{{ ue('Gerät') }}</th>
                <th scope="col">System</th>
                <th scope="col">IP</th>
                <th scope="col">{{ ue('Zeit') }}</th>
                <th scope="col">{{ ue('Gilt noch') }}</th>
                <th scope="col">{{ ue('Aktionen') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="anfrage in offene" :key="anfrage.id">
                <td class="mono anfrage__code">{{ anfrage.user_code }}</td>
                <td>{{ anfrage.geraet_name }}</td>
                <td>{{ herkunft_zeile(anfrage) }}</td>
                <td class="mono">{{ anfrage.ip }}</td>
                <td>{{ zeitpunkt(anfrage.erstellt) }}</td>
                <td>{{ frist(anfrage) }}</td>
                <td>
                  <div class="detail__kopf">
                    <WpButton
                      :label="ue('Bestätigen')"
                      variant="primary"
                      size="sm"
                      :aria-label="ue('Anfrage {0} bestätigen', anfrage.user_code)"
                      @press="zuBestaetigen = anfrage"
                    />
                    <WpButton
                      :label="ue('Ablehnen')"
                      variant="danger"
                      size="sm"
                      :aria-label="ue('Anfrage {0} ablehnen', anfrage.user_code)"
                      @press="zuAblehnen = anfrage"
                    />
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </Karte>
    </template>

    <template v-else>
    <div class="werkzeuge">
      <WpButton
        v-if="codesMoeglich"
        :label="ue('Gerät einbinden')"
        variant="primary"
        :icon="KeyRound"
        @press="einbindenOffen = true"
      />
      <WpButton :label="ue('Neu laden')" :icon="RefreshCw" @press="laden" />
    </div>

    <Karte
      v-if="entraAktiv"
      :titel="ue('So meldet sich der Benutzer am Gerät an')"
      :unter="ue('Mit Entra gibt es keine Einmal-Codes; jedes Gerät gehört einem Benutzer.')"
    >
      <ol class="schritte">
        <li>{{ ue('Der Benutzer öffnet den Client auf dem Gerät und wählt „Verbindung“.') }}</li>
        <li> {{ ue('Dort steht „Mit Microsoft anmelden“: Der Browser öffnet die Anmeldung des Servers.') }} </li>
        <li> {{ ue('Nach der Anmeldung zeigt der Server Konto, Gerät und Server; „Gerät anmelden“ schließt die Bestätigung ab.') }} </li>
        <li> {{ ue('Der Browser kehrt zum Client zurück. Die Gruppen kommen aus Entra; die Tools erscheinen beim nächsten Abgleich.') }} </li>
      </ol>
      <p class="blass"> {{ ue('Wer in keiner Entra-Gruppe ist, bekommt keine Tools. Das Gerät steht danach hier.') }} </p>
    </Karte>

    <Karte
      v-if="codesMoeglich"
      :titel="ue('So kommt ein Gerät ohne Entra herein')"
      :unter="ue('Beides gilt nebeneinander; der Einmal-Code bleibt.')"
    >
      <ol class="schritte">
        <li>
          <strong>{{ ue('Einmal-Code:') }}</strong> {{ ue('„Gerät einbinden“ erzeugt einen Code. Der Benutzer tippt ihn im Client ein; das Gerät ist sofort drin.') }} </li>
        <li>
          <strong>{{ ue('Anfrage bestätigen:') }}</strong> {{ ue('Der Benutzer wählt im Client „Anmeldung beim Admin anfragen“. Das Gerät zeigt einen kurzen Code – er steht dann unter') }} <em>{{ ue('Anfragen') }}</em>{{ ue(', und du bestätigst ihn mit den Gruppen.') }} </li>
      </ol>
      <p class="blass"> {{ ue('Der Code der Anfrage ist kein Geheimnis: er dient nur dem Vergleich. Eine Anfrage gilt zehn Minuten.') }} </p>
    </Karte>

    <template v-if="zustand.art === 'laedt'">
      <Leer :titel="ue('Lädt …')" :erklaerung="ue('Geräte, Gruppen und Einträge werden geholt.')" />
    </template>

    <template v-else-if="zustand.art === 'fehler'">
      <Karte :titel="ue('Nicht geladen')" :unter="zustand.text">
        <WpButton :label="ue('Neu laden')" :icon="RefreshCw" @press="laden" />
      </Karte>
    </template>

    <template v-else-if="zustand.daten.geraete.length === 0">
      <Leer
        :titel="ue('Noch keine Geräte')"
        :erklaerung="
          zustand.daten.entra
            ? ue('Geräte melden sich selbst an: Der Benutzer öffnet den Client und meldet sich mit Microsoft an.')
            : ue('Ein Gerät bindet sich mit einem Einmal-Code an den Server.')
        "
      >
        <template #aktion>
          <WpButton
            v-if="!zustand.daten.entra"
            :label="ue('Gerät einbinden')"
            variant="primary"
            :icon="KeyRound"
            @press="einbindenOffen = true"
          />
        </template>
      </Leer>
    </template>

    <Karte v-else :titel="ue('Geräte')" :unter="ue('Zeile öffnen zeigt den Zustand je Eintrag.')">
      <WpButton v-if="geraeteFilter" :label="ue('Alle Geräte anzeigen')" @press="geraeteFilter = undefined" />
      <p v-if="!sichtbar.length" role="status">{{ ue('Das Gerät ist nicht mehr verfügbar.') }}</p>
      <div v-else class="tabelle__rahmen">
        <table class="tabelle">
          <thead>
            <tr>
              <th scope="col">Name</th>
              <th scope="col">{{ ue('Besitzer') }}</th>
              <th scope="col">{{ ue('Gruppen') }}</th>
              <th scope="col">{{ ue('Verbunden') }}</th>
              <th scope="col">{{ ue('Zuletzt gesehen') }}</th>
              <th scope="col">{{ ue('Stand') }}</th>
            </tr>
          </thead>
          <tbody>
            <template
              v-for="(stand, i) in sichtbar"
              :key="stand.geraet.id"
            >
              <tr>
                <td>
                  <Klappknopf
                    class="geraetename"
                    :offen="offen === stand.geraet.id"
                    :steuert="`geraet-detail-${i}`"
                    @umschalten="umschalten(stand.geraet.id)"
                  >
                    {{ geraet_name(stand) }}
                  </Klappknopf>
                  <p class="mono blass">{{ stand.geraet.id }}</p>
                </td>
                <td>
                  <span :title="besitzer_hinweis(stand) ?? undefined">
                    {{ besitzer_text(stand) }}
                  </span>
                </td>
                <td>{{ gruppen_anzeige(stand) }}</td>
                <td>
                  <Status
                    :ton="stand.verbunden ? 'gut' : 'leise'"
                    :text="stand.verbunden ? ue('verbunden') : ue('getrennt')"
                  />
                </td>
                <td>{{ zeitpunkt(stand.zuletzt_gesehen) }}</td>
                <td>
                  <div class="stand">
                    <span :title="revisionen(stand)">
                      <Status :ton="stand_ton(stand)" :text="stand_text(stand)" />
                    </span>
                    <span
                      v-if="stand.meldung"
                      class="stand__client mono"
                      :title="client_veraltet(stand) ? ue('neueste Version {0}', neueste()) : ue('Client-Version')"
                    >
                      Client {{ stand.meldung.client_version }}
                    </span>
                    <Status
                      v-if="client_veraltet(stand)"
                      ton="warnung"
                      :text="ue('veraltet ({0})', neueste())"
                    />
                  </div>
                </td>
              </tr>

              <tr v-if="offen === stand.geraet.id" :id="`geraet-detail-${i}`">
                <td colspan="6">
                  <div class="detail">
                    <div class="detail__kopf">
                      <WpButton
                        :label="ue('Gruppen ändern')"
                        :icon="Users"
                        size="sm"
                        @press="bearbeiten(stand)"
                      />
                      <WpButton
                        :label="stand.geraet.gesperrt ? ue('Entsperren') : ue('Sperren')"
                        :icon="stand.geraet.gesperrt ? LockOpen : Lock"
                        size="sm"
                        :state="sperrt === stand.geraet.id ? 'busy' : 'default'"
                        @press="sperren(stand)"
                      />
                      <WpButton
                        :label="ue('Entfernen')"
                        variant="danger"
                        :icon="Trash2"
                        size="sm"
                        @press="zuLoeschen = stand"
                      />
                    </div>

                    <p class="blass">
                      {{ revisionen(stand) }} · Client
                      {{ stand.meldung?.client_version ?? "—" }}
                    </p>

                    <strong>{{ ue('Konfigurierte Zuweisungswege') }}</strong>
                    <p v-if="!zustand.daten.saetze">{{ ue('Sätze nicht abrufbar.') }}</p>
                    <ul v-else>
                      <li v-for="weg in zuweisungen(stand, zustand.daten.gruppen, zustand.daten.saetze)" :key="weg">
                        {{ weg }}
                      </li>
                    </ul>

                    <p
                      v-if="wird_aktualisiert(stand)"
                      class="detail__hinweis"
                      role="status"
                    > {{ ue('Der Server hat eine neue Revision; das Gerät übernimmt sie beim nächsten Abgleich.') }} </p>

                    <p v-if="!stand.meldung" class="blass"> {{ ue('Das Gerät hat sich noch nicht gemeldet.') }} </p>
                    <p
                      v-else-if="stand.meldung.eintraege.length === 0"
                      class="blass"
                    > {{ ue('Nichts zugewiesen: auf diesem Gerät läuft kein Eintrag.') }} </p>

                    <table
                      v-else
                      class="tabelle tabelle--innen"
                      :aria-label="ue('Zustand der Einträge auf {0}', geraet_name(stand))"
                    >
                      <thead>
                        <tr>
                          <th scope="col">{{ ue('Eintrag') }}</th>
                          <th scope="col">{{ ue('Kennung') }}</th>
                          <th scope="col">{{ ue('Zustand') }}</th>
                        </tr>
                      </thead>
                      <tbody>
                        <tr
                          v-for="[id, eintragZustand] in zustand_eintraege(stand)"
                          :key="id"
                        >
                          <td>{{ titel(id) }}</td>
                          <td class="mono">{{ id }}</td>
                          <td>
                            <Status
                              :ton="zustand_ton(eintragZustand)"
                              :text="zustand_text(eintragZustand)"
                            />
                          </td>
                        </tr>
                      </tbody>
                    </table>
                  </div>
                </td>
              </tr>
            </template>
          </tbody>
        </table>
      </div>
    </Karte>

    </template>

    <GeraetDialog
      v-model:offen="geraetDialogOffen"
      :stand="bearbeitet"
      :gruppen="gruppenListe"
      :client="client"
      @gespeichert="gespeichert"
      @neuladen="laden"
    />

    <EinbindenDialog
      v-if="codesMoeglich"
      v-model:offen="einbindenOffen"
      :gruppen="gruppenListe"
      :client="client"
    />

    <WpDialog
      :open="zuLoeschen !== null"
      :title="ue('Gerät entfernen')"
      :description="
        zuLoeschen
          ? ue('{0} ({1}) wird entfernt. Das Gerät muss sich danach neu einbinden.', geraet_name(zuLoeschen), zuLoeschen.geraet.id)
          : ''
      "
      tone="error"
      @update:open="(wert) => (!wert ? schliesseLoeschen() : undefined)"
    >
      <p v-if="loeschfehler" class="fehler" role="alert">{{ loeschfehler }}</p>
      <template #actions>
        <WpButton :label="ue('Abbrechen')" @press="schliesseLoeschen" />
        <WpButton
          :label="ue('Entfernen')"
          variant="danger"
          :state="loescht ? 'busy' : 'default'"
          @press="entfernen"
        />
      </template>
    </WpDialog>

    <AnfrageDialog
      :anfrage="zuBestaetigen"
      :gruppen="gruppenListe"
      :client="client"
      @fertig="anfrage_bestaetigt"
      @schliessen="zuBestaetigen = null"
    />

    <WpDialog
      :open="zuAblehnen !== null"
      :title="ue('Anmeldung ablehnen')"
      :description="
        zuAblehnen
          ? ue('Die Anfrage {0} von {1} wird abgelehnt. Das Gerät bekommt kein Token.', zuAblehnen.user_code, zuAblehnen.geraet_name)
          : ''
      "
      tone="error"
      @update:open="(wert) => (!wert ? (zuAblehnen = null) : undefined)"
    >
      <p class="blass"> {{ ue('Der Benutzer kann jederzeit erneut anfragen – zum Beispiel, wenn nur der Code verwechselt wurde.') }} </p>
      <template #actions>
        <WpButton :label="ue('Abbrechen')" @press="zuAblehnen = null" />
        <WpButton
          :label="ue('Ablehnen')"
          variant="danger"
          :state="lehntAb ? 'busy' : 'default'"
          @press="ablehnen"
        />
      </template>
    </WpDialog>
  </div>
</template>

<style scoped>
/* Stand, Client-Version und „veraltet“ nebeneinander, mit Abstand; bricht
   in schmalen Spalten zeilenweise um, statt die Teile aneinanderzukleben. */
.stand {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--wp-space-1) var(--wp-space-2);
}

.anfrage__code {
  font-family: var(--wp-font-family-mono);
  font-size: var(--wp-font-size-lg);
}

.seite {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-4);
}

.werkzeuge {
  display: flex;
  gap: var(--wp-space-2);
  flex-wrap: wrap;
}

.meldung {
  display: flex;
}

.fehler {
  color: var(--wp-color-status-error);
  font-size: var(--wp-font-size-sm);
}

.geraetename {
  min-inline-size: max-content;
}

.tabelle__rahmen {
  overflow-x: auto;
}

.detail {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-2);
}

.detail__kopf {
  display: flex;
  gap: var(--wp-space-2);
  flex-wrap: wrap;
}

.detail__hinweis {
  padding-left: var(--wp-space-3);
  border-left: var(--wp-space-1) solid var(--wp-color-signal-default);
  color: var(--wp-color-text-muted);
  font-size: var(--wp-font-size-sm);
}

.tabelle--innen {
  margin-top: var(--wp-space-1);
}

.schritte {
  display: flex;
  flex-direction: column;
  gap: var(--wp-space-1);
  margin: 0;
  padding-left: var(--wp-space-4);
}

.schritte li::marker {
  color: var(--wp-color-accent-default);
}
</style>

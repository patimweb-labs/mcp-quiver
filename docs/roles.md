# Roles

**Deutsch:** [roles.de.md](roles.de.md)

Three roles, one table: Root (break-glass access, exactly one), Admin and
Member. What somebody may do is defined by **rights**, not by the name of the
role. The server applies the highest role — per user or through an Entra group
— read fresh from the database on every request; revoking it takes effect
immediately, even within a running session.

| Right | Root | Admin | Member |
| --- | :-: | :-: | :-: |
| own profile, own groups, own assigned tools (title, description) | – | yes | yes |
| own devices: view, rename, unregister | – | yes | yes |
| library, sets, groups, all devices | yes | yes | no |
| users: view, block, re-check, delete | yes | yes | no |
| grant and revoke roles | yes | yes | no |
| audit trail | yes | yes | no |

In the administration a member sees only *Overview* (profile, groups, tools)
and *My devices*; any other address shows "no access". They never see commands,
environment, values or defaults of an entry, and never other users, devices or
groups. The header shows the role and, if it comes through a group, where it
comes from ("Admin via group Operations").

## Groups

Groups decide who gets which set — local groups or Microsoft Entra ID groups.
A group can also be given to a user by hand, from either side — the user's
*Groups* or the group's *Members*. Where each membership comes from is visible;
what comes from Entra can only be changed in Entra.

| Groups of a user | Members of a group |
| --- | --- |
| ![Groups of a user: one from Entra, one by hand, the add list floating above the dialog](bilder/admin-dark-benutzer-gruppen.png) | ![Members of a group with the add list floating above the dialog](bilder/admin-dark-gruppen-mitglieder.png) |

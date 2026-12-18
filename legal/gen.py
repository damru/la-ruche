#!/usr/bin/env python3
"""Genere la matrice des delais copropriete (evenement -> delai -> ancre)
et calcule les vecteurs de test par le code, pas a la main."""
import json, datetime as dt

# --- jours feries fixes + mobiles (France metropolitaine) ---
def easter(y):
    a = y % 19; b = y // 100; c = y % 100
    d = b // 4; e = b % 4; f = (b + 8) // 25; g = (b - f + 1) // 3
    h = (19 * a + b - d - g + 15) % 30
    i = c // 4; k = c % 4
    l = (32 + 2 * e + 2 * i - h - k) % 7
    m = (a + 11 * h + 22 * l) // 451
    month = (h + l - 7 * m + 114) // 31
    day = ((h + l - 7 * m + 114) % 31) + 1
    return dt.date(y, month, day)

def feries(y):
    e = easter(y)
    return {
        dt.date(y, 1, 1), e + dt.timedelta(1), dt.date(y, 5, 1), dt.date(y, 5, 8),
        e + dt.timedelta(39), e + dt.timedelta(50), dt.date(y, 7, 14),
        dt.date(y, 8, 15), dt.date(y, 11, 1), dt.date(y, 11, 11), dt.date(y, 12, 25),
    }

def is_ouvre(d):
    return d.weekday() < 5 and d not in feries(d.year)

def proroge(d):
    while not is_ouvre(d):
        d += dt.timedelta(1)
    return d

def add_months(d, n):
    y = d.year + (d.month - 1 + n) // 12
    m = (d.month - 1 + n) % 12 + 1
    # art. 642 CPC : expire le jour de meme quantieme ; si absent, dernier jour du mois
    last = [31, 29 if (y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)) else 28,
            31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m - 1]
    return dt.date(y, m, min(d.day, last))

# --- regles ---
def convocation(ag):            # art. 9 decret 67-223 : 21 jours au moins avant
    return ag - dt.timedelta(21)

def vote_corresp(ag):           # art. 9 bis : reception 3 jours francs avant => dernier jour = ag-4
    return ag - dt.timedelta(4)

def notif_pv(ag):               # art. 42 al. 3 loi 1965 : 1 mois suivant l'AG
    return add_months(ag, 1)

def contestation(notif, prorogation=True):
    d = add_months(notif, 2)    # art. 42 al. 2 loi 1965 : 2 mois a compter de la notification
    return proroge(d) if prorogation else d

def postal_effet(reception, le_jour_de_lag=False, ag=None):
    if le_jour_de_lag:
        return ag
    return reception + dt.timedelta(9)   # lendemain du 8e jour suivant la reception

def med_decheance(med):         # art. 19-2 loi 1965 : 30 jours
    return med + dt.timedelta(30)

D = dt.date
vec = {
    "convocation_notice": [(D(2027,6,15), convocation(D(2027,6,15)))],
    "vote_correspondance_reception": [(D(2027,6,15), vote_corresp(D(2027,6,15))),
                                      (D(2027,9,6), vote_corresp(D(2027,9,6)))],
    "notification_pv": [(D(2027,6,15), notif_pv(D(2027,6,15))),
                        (D(2027,1,31), notif_pv(D(2027,1,31))),
                        (D(2026,8,31), notif_pv(D(2026,8,31)))],
    "contestation": [(D(2027,7,15), contestation(D(2027,7,15))),
                     (D(2027,1,31), contestation(D(2027,1,31))),
                     (D(2027,3,15), contestation(D(2027,3,15)))],
    "postal_option_effect": [(D(2027,3,1), postal_effet(D(2027,3,1)))],
}
for k, v in vec.items():
    for a, r in v:
        print(f"{k:32} {a} -> {r}  ({r.strftime('%A')})")
print()
print("contestation 2027-03-15 sans prorogation:", contestation(D(2027,3,15), False),
      "| avec:", contestation(D(2027,3,15)))
print("feries 2027:", sorted(str(x) for x in feries(2027) if x.month in (5,)))
print("postal effet 2027-03-01:", postal_effet(D(2027,3,1)))
print("MED 2027-02-10 ->", med_decheance(D(2027,2,10)))

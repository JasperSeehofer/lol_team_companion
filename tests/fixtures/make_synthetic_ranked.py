#!/usr/bin/env python3
"""Writes the SYNTHETIC ranked game of M311 (nothing here came from Riot):

  synthetic_ranked_match.json     a match-v5 match, queue 420, 24:10 long
  synthetic_ranked_timeline.json  its timeline, a frame for every minute 0-24

Names, PUUIDs and ids are invented. The player the tests look at is
participant 3 (blue, MIDDLE, Ahri); the lane opponent is participant 8 (red,
MIDDLE, Syndra). Run from anywhere: python3 tests/fixtures/make_synthetic_ranked.py
"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
MATCH_ID = "EUW1_9000000001"
START = 1_764_000_000_000
DURATION = 24 * 60 + 10
POS = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"]
CHAMPS = [("Garen", 86), ("Vi", 254), ("Ahri", 103), ("Jinx", 222), ("Thresh", 412),
          ("Darius", 122), ("Amumu", 32), ("Syndra", 134), ("Caitlyn", 51), ("Lulu", 117)]

# (ms, killer, victim, assists, x, y); killer 0 would be an execution.
KILLS = [
    (245_000, 8, 3, [7], 6900, 7100),      # participant 3 dies in their own half
    (400_000, 3, 8, [2], 8300, 8200),
    (510_000, 7, 3, [8], 9200, 9000),      # enemy half, 320 gold ahead
    (655_000, 4, 9, [5], 12800, 3900),
    (800_000, 8, 3, [6, 7], 10500, 10100), # enemy half, behind in gold
    (1_005_000, 3, 10, [1, 2], 9700, 5200),
    (1_150_000, 9, 3, [10], 4000, 4200),   # own half
    (1_290_000, 6, 1, [], 2100, 9900),
]


def gold(pid, minute):
    """Total gold at a minute mark."""
    if pid == 3:
        return 500 + 380 * minute if minute <= 9 else 3920 + 300 * (minute - 9)
    if pid == 8:
        return 500 + (340 * minute if minute <= 8 else 2720 + 420 * (minute - 8))
    return 500 + (300 + 10 * (pid % 5)) * minute


def cs(pid, minute):
    """(lane minions, jungle monsters) at a minute mark."""
    if POS[(pid - 1) % 5] == "JUNGLE":
        return minute, 5 * minute
    if POS[(pid - 1) % 5] == "UTILITY":
        return minute, 0
    rate = {3: 7.5, 8: 7.0}.get(pid, 6.5)
    extra = 8 if pid == 8 and minute >= 13 else 0
    return int(rate * max(minute - 1, 0)) + extra, (4 if pid == 3 and minute >= 8 else 0)


def xp(pid, minute):
    return {3: 410, 8: 425}.get(pid, 390) * minute


def frame(pid, minute):
    lane, jungle = cs(pid, minute)
    zero = lambda keys: {k: 0 for k in keys.split()}
    stats = zero("abilityPower armor armorPen armorPenPercent attackDamage attackSpeed "
                 "bonusArmorPenPercent bonusMagicPenPercent ccReduction cooldownReduction health healthMax "
                 "healthRegen lifesteal magicPen magicPenPercent magicResist movementSpeed omnivamp "
                 "physicalVamp power powerMax powerRegen spellVamp")
    damage = zero("magicDamageDone magicDamageDoneToChampions magicDamageTaken physicalDamageDone "
                  "physicalDamageDoneToChampions physicalDamageTaken totalDamageDone "
                  "totalDamageDoneToChampions totalDamageTaken trueDamageDone trueDamageDoneToChampions "
                  "trueDamageTaken")
    side = 1 if pid <= 5 else -1
    return {"participantId": pid, "championStats": stats, "damageStats": damage, "currentGold": 200,
            "goldPerSecond": 0, "jungleMinionsKilled": jungle, "minionsKilled": lane,
            "level": min(18, 1 + minute * 2 // 3), "timeEnemySpentControlled": 0,
            "totalGold": gold(pid, minute), "xp": xp(pid, minute),
            "position": {"x": 7400 - side * 900, "y": 7400 - side * 900}}


def timeline():
    events = [dict(type="CHAMPION_KILL", timestamp=t, killerId=k, victimId=v, assistingParticipantIds=a,
                   bounty=300, killStreakLength=0, shutdownBounty=0, position={"x": x, "y": y})
              for t, k, v, a, x, y in KILLS]
    for pid in range(1, 11):
        for t, item in ((1_000 + pid * 100, 1055), (430_000 + pid * 900, 1001), (860_000 + pid * 900, 3020)):
            events.append(dict(type="ITEM_PURCHASED", timestamp=t, participantId=pid, itemId=item))
        events.append(dict(type="WARD_PLACED", timestamp=180_000 + pid * 7_000, creatorId=pid,
                           wardType="YELLOW_TRINKET"))
        events.append(dict(type="SKILL_LEVEL_UP", timestamp=20_000 + pid, participantId=pid, skillSlot=1,
                           levelUpType="NORMAL"))
    events += [
        dict(type="ELITE_MONSTER_KILL", timestamp=700_000, killerId=2, killerTeamId=100, bounty=0,
             monsterType="DRAGON", monsterSubType="FIRE_DRAGON", position={"x": 9866, "y": 4414}),
        dict(type="BUILDING_KILL", timestamp=960_000, killerId=3, teamId=200, bounty=0, laneType="MID_LANE",
             buildingType="TOWER_BUILDING", towerType="OUTER_TURRET", position={"x": 8955, "y": 8510}),
        dict(type="GAME_END", timestamp=DURATION * 1000, gameId=9000000001, winningTeam=100,
             realTimestamp=START + DURATION * 1000),
    ]
    events.sort(key=lambda e: e["timestamp"])
    frames, last = [], -1
    for minute in range(0, 26):
        # Riot's frames drift a few ms per minute; the last one is the end of the game.
        ts = minute * 60_000 + minute * 17 if minute < 25 else DURATION * 1000
        here = [e for e in events if last < e["timestamp"] <= ts]
        last = ts
        frames.append({"timestamp": ts, "events": here,
                       "participantFrames": {str(p): frame(p, min(minute, 24)) for p in range(1, 11)}})
    return {"metadata": {"dataVersion": "2", "matchId": MATCH_ID, "participants": puuids()},
            "info": {"endOfGameResult": "GameComplete", "frameInterval": 60000, "gameId": 9000000001,
                     "participants": [{"participantId": i + 1, "puuid": p} for i, p in enumerate(puuids())],
                     "frames": frames}}


def puuids():
    return [f"synthetic-puuid-{i:02d}" for i in range(1, 11)]


INTS = """baronKills champExperience champLevel championTransform consumablesPurchased damageDealtToObjectives
damageDealtToTurrets damageSelfMitigated detectorWardsPlaced doubleKills dragonKills goldSpent inhibitorKills
itemsPurchased killingSprees largestCriticalStrike largestKillingSpree largestMultiKill longestTimeSpentLiving
magicDamageDealt magicDamageDealtToChampions magicDamageTaken nexusKills objectivesStolen objectivesStolenAssists
pentaKills physicalDamageDealt physicalDamageDealtToChampions physicalDamageTaken profileIcon quadraKills
sightWardsBoughtInGame spell1Casts spell2Casts spell3Casts spell4Casts summoner1Casts summoner2Casts summonerLevel
timeCCingOthers totalDamageDealt totalDamageShieldedOnTeammates totalDamageTaken totalHeal totalHealsOnTeammates
totalTimeCCDealt totalTimeSpentDead totalUnitsHealed tripleKills trueDamageDealt trueDamageDealtToChampions
trueDamageTaken turretKills unrealKills visionWardsBoughtInGame wardsKilled wardsPlaced""".split()
BOOLS = """firstBloodAssist firstBloodKill firstTowerAssist firstTowerKill gameEndedInEarlySurrender
gameEndedInSurrender teamEarlySurrendered""".split()


def participant(pid):
    champ, key = CHAMPS[pid - 1]
    pos = POS[(pid - 1) % 5]
    lane, jungle = cs(pid, 24)
    p = {k: 0 for k in INTS} | {k: False for k in BOOLS}
    p |= {"participantId": pid, "puuid": puuids()[pid - 1], "summonerId": f"synthetic-summoner-{pid:02d}",
          "summonerName": f"Synthetic {pid}", "riotIdGameName": f"Synthetic {pid}", "riotIdTagline": "TEST",
          "championId": key, "championName": champ, "teamId": 100 if pid <= 5 else 200, "win": pid <= 5,
          "teamPosition": pos, "individualPosition": pos, "lane": pos if pos in ("TOP", "JUNGLE", "MIDDLE") else "BOTTOM",
          "role": "SOLO", "kills": sum(k == pid for _, k, *_ in KILLS), "deaths": sum(v == pid for _, _, v, *_ in KILLS),
          "assists": sum(pid in a for _, _, _, a, *_ in KILLS), "totalMinionsKilled": lane,
          "neutralMinionsKilled": jungle, "visionScore": 10 + 2 * pid, "timePlayed": DURATION,
          "totalDamageDealtToChampions": 9000 + 1100 * pid, "goldEarned": gold(pid, 24),
          "summoner1Id": 4, "summoner2Id": 14,
          "perks": {"statPerks": {"defense": 5002, "flex": 5008, "offense": 5005}, "styles": []}}
    p |= {f"item{i}": item for i, item in enumerate([1055, 1001, 3020, 0, 0, 0, 3340])}
    return p


def match():
    objective = lambda kills: {"first": kills > 0, "kills": kills}
    team = lambda tid: {"teamId": tid, "win": tid == 100, "bans": [],
                        "objectives": {"baron": objective(0), "champion": objective(3 if tid == 100 else 5),
                                       "dragon": objective(1 if tid == 100 else 0), "inhibitor": objective(0),
                                       "riftHerald": objective(0), "tower": objective(1 if tid == 100 else 0)}}
    return {"metadata": {"dataVersion": "2", "matchId": MATCH_ID, "participants": puuids()},
            "info": {"endOfGameResult": "GameComplete", "gameCreation": START - 60_000, "gameDuration": DURATION,
                     "gameStartTimestamp": START, "gameEndTimestamp": START + DURATION * 1000, "gameId": 9000000001,
                     "gameMode": "CLASSIC", "gameType": "MATCHED_GAME", "gameName": "synthetic", "mapId": 11,
                     "gameVersion": "15.24.612.1234", "platformId": "EUW1", "queueId": 420, "tournamentCode": "",
                     "participants": [participant(i) for i in range(1, 11)], "teams": [team(100), team(200)]}}


def write(name, doc):
    (HERE / name).write_text(json.dumps(doc, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    write("synthetic_ranked_match.json", match())
    write("synthetic_ranked_timeline.json", timeline())
    for m in (8, 10, 13, 15, 19):
        d = lambda f: f(3, m) - f(8, m)
        print(m, "gold", d(gold), "xp", d(xp), "cs", sum(cs(3, m)) - sum(cs(8, m)))

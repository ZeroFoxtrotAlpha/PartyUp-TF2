// PartyUp's Frontier Defense: what comes in every wave, and when.
//
// The lists are written for four players on Regular. Fewer players or an easier difficulty means
// fewer drops, more players or a harder one means more. A map without a list of its own gets the
// one at the end, which takes whatever routes the map has.

global function PUFD_WavesInit
global function PUFD_WaveCount
global function PUFD_BuildWave
global function PUFD_RunWave
global function PUFD_ShowWave
global function PUFD_WaveIds
global function PUFD_HasOwnWaves

struct WaveRow
{
	int wave
	float at
	string kind
	int drops
	string route
	int from // the easiest difficulty it's in
}

struct
{
	array<WaveRow> rows
	int waves = 0
	bool own = false
} file

const float QUIET_SKIP = 4.0 // nobody left to fight: the next group doesn't let you wait
const float STALLED = 100.0 // nothing changes for this long: whoever is left is stuck
const int MOST_KINDS_SHOWN = 9 // the game's own wave list has nine places

void function PUFD_WavesInit()
{
	switch ( GetMapName() )
	{
		case "mp_forwardbase_kodai":
			Waves_Kodai()
			break
		case "mp_black_water_canal":
			Waves_BlackWaterCanal()
			break
		case "mp_homestead":
			Waves_Homestead()
			break
		case "mp_angel_city":
			Waves_AngelCity()
			break
		default:
			Waves_AnyMap()
			return
	}
	file.own = true
}

bool function PUFD_HasOwnWaves()
{
	return file.own
}

int function PUFD_WaveCount()
{
	return file.waves
}

void function Row( int wave, float at, string kind, int drops, string route = "", int from = 0 )
{
	WaveRow row
	row.wave = wave - 1
	row.at = at
	row.kind = kind
	row.drops = drops
	row.route = route
	row.from = from
	file.rows.append( row )
	file.waves = maxint( file.waves, wave )
}

float function PlayersScale( int players )
{
	switch ( players )
	{
		case 0:
		case 1:
			return 0.45
		case 2:
			return 0.65
		case 3:
			return 0.85
		case 4:
			return 1.0
	}
	return 1.0 + 0.15 * ( minint( players, 8 ) - 4 )
}

float function DifficultyScale()
{
	switch ( FD_GetDifficultyLevel() )
	{
		case eFDDifficultyLevel.EASY:
			return 0.75
		case eFDDifficultyLevel.NORMAL:
			return 1.0
		case eFDDifficultyLevel.HARD:
			return 1.2
		case eFDDifficultyLevel.MASTER:
			return 1.35
		case eFDDifficultyLevel.INSANE:
			return 1.5
	}
	return 1.0
}

// One Titan in how many is an elite one. 0 is none.
int function EliteEvery()
{
	switch ( FD_GetDifficultyLevel() )
	{
		case eFDDifficultyLevel.HARD:
			return 4
		case eFDDifficultyLevel.MASTER:
			return 2
		case eFDDifficultyLevel.INSANE:
			return 1
	}
	return 0
}

bool function IsNamedTitan( string kind )
{
	return [ "ion", "tone", "scorch", "legion", "ronin", "northstar", "monarch" ].contains( kind )
}

// The groups of one wave for this many players on this difficulty.
array<PUFD_Group> function PUFD_BuildWave( int wave, int players )
{
	float scale = PlayersScale( players ) * DifficultyScale()
	int eliteEvery = EliteEvery()
	int titans = 0
	table<string, float> owed // so that small numbers don't all round the same way
	array<PUFD_Group> groups

	foreach ( WaveRow row in file.rows )
	{
		if ( row.wave != wave || row.from > FD_GetDifficultyLevel() )
			continue
		if ( row.kind == "mortar" && PUFD_MortarSpots() == 0 )
			continue
		if ( !( row.kind in owed ) )
			owed[ row.kind ] <- 0.66
		owed[ row.kind ] += row.drops * scale
		int drops = int( owed[ row.kind ] )
		owed[ row.kind ] -= float( drops )

		string kind = row.kind
		if ( drops > 0 && IsNamedTitan( kind ) )
		{
			titans += drops
			if ( eliteEvery > 0 && titans % eliteEvery < drops )
				kind = "elite " + kind
		}
		if ( drops == 0 )
			continue
		PUFD_Group group
		group.at = row.at
		group.kind = kind
		group.drops = drops
		group.route = row.route
		groups.append( group )
	}

	// Nothing at all would leave a wave with nothing to do.
	if ( groups.len() == 0 )
	{
		PUFD_Group group
		group.kind = "grunts"
		group.drops = 1
		groups.append( group )
	}
	groups.sort( SoonerFirst )
	return groups
}

int function SoonerFirst( PUFD_Group a, PUFD_Group b )
{
	if ( a.at < b.at )
		return -1
	if ( a.at > b.at )
		return 1
	return 0
}

// What the game's own wave list shows, the most of a kind first. Always nine, -1 is an empty place.
array<int> function PUFD_WaveIds( array<PUFD_Group> groups )
{
	array<int> ids
	foreach ( PUFD_Group group in groups )
	{
		int id = PUFD_FindKind( group.kind ).id
		if ( !ids.contains( id ) && ids.len() < MOST_KINDS_SHOWN )
			ids.append( id )
	}
	ids.sort()
	while ( ids.len() < MOST_KINDS_SHOWN )
		ids.append( -1 )
	return ids
}

// The numbers next to the pictures, and the bar with how many are left.
void function PUFD_ShowWave( array<PUFD_Group> groups )
{
	table<string, int> counts
	foreach ( int id in [
		eFD_AITypeIDs.TITAN, eFD_AITypeIDs.TITAN_NUKE, eFD_AITypeIDs.TITAN_ARC, eFD_AITypeIDs.TITAN_MORTAR, eFD_AITypeIDs.GRUNT, eFD_AITypeIDs.SPECTRE,
		eFD_AITypeIDs.SPECTRE_MORTAR, eFD_AITypeIDs.STALKER, eFD_AITypeIDs.REAPER, eFD_AITypeIDs.TICK, eFD_AITypeIDs.DRONE, eFD_AITypeIDs.DRONE_CLOAK
	] )
		counts[ FD_GetAINetIndex_byAITypeID( id ) ] <- 0

	int total = 0
	foreach ( PUFD_Group group in groups )
	{
		PUFD_Kind kind = PUFD_FindKind( group.kind )
		string name = FD_GetAINetIndex_byAITypeID( kind.id )
		counts[ name ] += group.drops * kind.size
		if ( kind.id != eFD_AITypeIDs.DRONE_CLOAK )
			total += group.drops * kind.size
	}
	foreach ( string name, int count in counts )
		SetGlobalNetInt( name, count )
	SetGlobalNetInt( "FD_AICount_Total", total )
	SetGlobalNetInt( "FD_AICount_Current", total )
}

// Sends everything in, and comes back when all of it is beaten.
void function PUFD_RunWave( array<PUFD_Group> groups )
{
	float clock = 0.0
	float quiet = 0.0
	int next = 0
	int lastLeft = -1
	float changed = Time()
	int said = 6
	PUFD_HarvesterMark()

	while ( true )
	{
		while ( next < groups.len() && groups[ next ].at <= clock )
		{
			PUFD_Group group = groups[ next ]
			for ( int i = 0; i < group.drops; i++ )
				PUFD_Send( group.kind, group.route )
			next++
		}

		wait 0.5
		clock += 0.5

		int left = PUFD_FightersLeft() + PUFD_StillComing()
		if ( left == 0 )
		{
			if ( next >= groups.len() )
				break
			quiet += 0.5
			if ( quiet >= QUIET_SKIP )
				clock = max( clock, groups[ next ].at )
		}
		else
			quiet = 0.0

		if ( next < groups.len() )
		{
			changed = Time()
			continue
		}

		if ( left <= 5 && left < said )
		{
			said = left
			PlayFactionDialogueToTeam( "fd_waveCleanup" + left, TEAM_MILITIA )
		}

		// Everybody is here. When nothing happens any more, somebody stands where nobody finds them.
		if ( left != lastLeft || PUFD_HarvesterHurtSince() > 0.0 || Time() - PUFD_LastFight() < 20.0 )
		{
			lastLeft = left
			changed = Time()
			PUFD_HarvesterMark()
		}
		if ( Time() - changed > STALLED )
		{
			print( "PartyUp: nothing happened for " + int( STALLED ) + " seconds, so the last " + left + " enemies were taken out" )
			PUFD_ClearEnemies()
			break
		}
	}
	RemoveLeftoverCloakedDrones()
}

// ---------------------------------------------------------------------------------------------
// Forwardbase Kodai
// ---------------------------------------------------------------------------------------------

void function Waves_Kodai()
{
	int REGULAR = eFDDifficultyLevel.NORMAL
	int HARD = eFDDifficultyLevel.HARD
	int MASTER = eFDDifficultyLevel.MASTER

	// King of the Hill
	Row( 1, 0, "grunts", 2, "hillRoute" )
	Row( 1, 10, "grunts", 1, "platformRoute" )
	Row( 1, 28, "grunts", 2, "platformRoute" )
	Row( 1, 36, "spectres", 1, "hillRoute" )
	Row( 1, 50, "grunts", 2, "underRoute" )
	Row( 1, 62, "tone", 1, "platformRoute" )
	Row( 1, 78, "spectres", 1, "cliffRouteRight" )
	Row( 1, 92, "ion", 1, "hillRoute" )
	Row( 1, 100, "grunts", 2, "platformRoute" )
	Row( 1, 112, "legion", 1, "platformRoute", REGULAR )
	Row( 1, 116, "ronin", 1, "underRoute", HARD )
	Row( 1, 120, "stalkers", 2, "hillRoute", HARD )

	// Vantage Point
	Row( 2, 0, "stalkers", 2, "cliffRouteRight" )
	Row( 2, 8, "ticks", 1, "underRoute" )
	Row( 2, 26, "northstar", 1, "cliffRouteLeft" )
	Row( 2, 32, "stalkers", 1, "cliffRouteLeft" )
	Row( 2, 52, "ronin", 1, "underRoute" )
	Row( 2, 60, "ticks", 2, "platformRoute" )
	Row( 2, 76, "tone", 1, "platformRoute" )
	Row( 2, 80, "cloak", 1, "platformRoute" )
	Row( 2, 96, "stalkers", 2, "hillRoute" )
	Row( 2, 108, "scorch", 1, "platformRoute" )
	Row( 2, 124, "northstar", 1, "cliffRouteRight", REGULAR )
	Row( 2, 128, "ticks", 2, "hillRoute", REGULAR )
	Row( 2, 132, "ion", 1, "hillRoute", HARD )
	Row( 2, 140, "reaper", 1, "underRoute", HARD )

	// Over, Under, and Around
	Row( 3, 0, "grunts", 2, "hillRoute" )
	Row( 3, 6, "drones", 1, "platformRoute" )
	Row( 3, 22, "reaper", 1, "underRoute" )
	Row( 3, 32, "spectres", 2, "cliffRouteLeft" )
	Row( 3, 46, "drones", 2, "hillRoute" )
	Row( 3, 60, "arc", 1, "platformRoute" )
	Row( 3, 64, "tone", 1, "platformRoute" )
	Row( 3, 80, "reaper", 1, "cliffRouteRight" )
	Row( 3, 90, "stalkers", 2, "underRoute" )
	Row( 3, 106, "drones", 2, "cliffRouteRight" )
	Row( 3, 114, "arc", 1, "underRoute", REGULAR )
	Row( 3, 120, "legion", 1, "cliffRouteLeft" )
	Row( 3, 134, "reaper", 1, "hillRoute", REGULAR )
	Row( 3, 140, "ronin", 1, "underRoute" )
	Row( 3, 146, "arc", 1, "hillRoute", HARD )
	Row( 3, 150, "northstar", 1, "cliffRouteLeft", HARD )

	// Valley of the Blind
	Row( 4, 0, "mortar", 1, "cliffRouteLeft" )
	Row( 4, 5, "grunts", 2, "hillRoute" )
	Row( 4, 26, "nuke", 1, "platformRoute" )
	Row( 4, 28, "cloak", 1, "platformRoute" )
	Row( 4, 38, "spectres", 2, "underRoute" )
	Row( 4, 54, "mortar", 2, "cliffRouteRight" )
	Row( 4, 62, "scorch", 1, "platformRoute" )
	Row( 4, 78, "nuke", 2, "underRoute" )
	Row( 4, 80, "cloak", 1, "underRoute" )
	Row( 4, 92, "ticks", 2, "hillRoute" )
	Row( 4, 104, "reaper", 1, "cliffRouteLeft" )
	Row( 4, 112, "ion", 1, "platformRoute" )
	Row( 4, 118, "northstar", 1, "cliffRouteRight", REGULAR )
	Row( 4, 130, "mortar", 1, "cliffRouteLeft", REGULAR )
	Row( 4, 142, "nuke", 1, "platformRoute", REGULAR )
	Row( 4, 146, "mortar", 1, "cliffRouteRight", HARD )
	Row( 4, 150, "arc", 1, "hillRoute", HARD )
	Row( 4, 156, "nuke", 1, "hillRoute", MASTER )

	// All Your Forward Base
	Row( 5, 0, "drones", 2, "hillRoute" )
	Row( 5, 4, "stalkers", 2, "hillRoute" )
	Row( 5, 18, "legion", 1, "platformRoute" )
	Row( 5, 28, "reaper", 2, "underRoute" )
	Row( 5, 38, "arc", 1, "platformRoute" )
	Row( 5, 46, "nuke", 1, "platformRoute" )
	Row( 5, 48, "cloak", 1, "platformRoute" )
	Row( 5, 62, "mortar", 2, "cliffRoute" )
	Row( 5, 76, "tone", 1, "platformRoute" )
	Row( 5, 80, "ion", 1, "underRoute" )
	Row( 5, 92, "grunts", 3, "hillRoute" )
	Row( 5, 102, "reaper", 1, "cliffRouteLeft" )
	Row( 5, 114, "arc", 1, "underRoute" )
	Row( 5, 124, "nuke", 2, "platformRoute" )
	Row( 5, 126, "cloak", 1, "platformRoute" )
	Row( 5, 138, "monarch", 1, "platformRoute" )
	Row( 5, 146, "scorch", 1, "cliffRouteRight" )
	Row( 5, 152, "ronin", 1, "underRoute", REGULAR )
	Row( 5, 160, "stalkers", 2, "hillRoute" )
	Row( 5, 168, "elite legion", 1, "platformRoute", REGULAR )
	Row( 5, 172, "reaper", 2, "hillRoute", HARD )
	Row( 5, 180, "elite tone", 1, "hillRoute", HARD )
	Row( 5, 186, "nuke", 2, "underRoute", MASTER )
}

// ---------------------------------------------------------------------------------------------
// Black Water Canal
// ---------------------------------------------------------------------------------------------

void function Waves_BlackWaterCanal()
{
	int REGULAR = eFDDifficultyLevel.NORMAL
	int HARD = eFDDifficultyLevel.HARD
	int MASTER = eFDDifficultyLevel.MASTER

	Row( 1, 0, "grunts", 2, "centerRoute" )
	Row( 1, 12, "grunts", 1, "rightStreet" )
	Row( 1, 26, "spectres", 1, "leftStreet" )
	Row( 1, 40, "grunts", 2, "leftCanal" )
	Row( 1, 56, "ronin", 1, "centerRouteLeft" )
	Row( 1, 70, "stalkers", 1, "rightStreet" )
	Row( 1, 84, "tone", 1, "bridgeFlankRoute" )
	Row( 1, 94, "grunts", 2, "centerRoute" )
	Row( 1, 108, "ion", 1, "centerRouteRight", REGULAR )
	Row( 1, 114, "spectres", 2, "leftStreet", HARD )
	Row( 1, 120, "scorch", 1, "rightStreet", HARD )

	Row( 2, 0, "ticks", 2, "leftStreet" )
	Row( 2, 8, "spectres", 1, "centerRoute" )
	Row( 2, 26, "arc", 1, "centerRouteLeft" )
	Row( 2, 36, "stalkers", 2, "rightStreet" )
	Row( 2, 52, "legion", 1, "centerRouteRight" )
	Row( 2, 58, "cloak", 1, "centerRouteRight" )
	Row( 2, 72, "ticks", 2, "leftCanal" )
	Row( 2, 86, "scorch", 1, "leftStreet" )
	Row( 2, 96, "spectres", 2, "bridgeFlankRoute" )
	Row( 2, 110, "arc", 1, "rightStreet", REGULAR )
	Row( 2, 116, "ronin", 1, "leftCanal", REGULAR )
	Row( 2, 126, "reaper", 1, "centerRoute", HARD )
	Row( 2, 132, "tone", 1, "bridgeFlankRoute", HARD )

	Row( 3, 0, "reaper", 1, "centerRoute" )
	Row( 3, 8, "grunts", 2, "leftStreet" )
	Row( 3, 24, "mortar", 1, "bridgeFlankRoute" )
	Row( 3, 36, "drones", 2, "centerRoute" )
	Row( 3, 50, "ion", 1, "rightStreet" )
	Row( 3, 58, "mortar", 1, "centerRouteRight" )
	Row( 3, 72, "reaper", 1, "leftCanal" )
	Row( 3, 84, "stalkers", 2, "centerRoute" )
	Row( 3, 96, "northstar", 1, "bridgeFlankRoute" )
	Row( 3, 108, "drones", 2, "leftStreet" )
	Row( 3, 118, "mortar", 1, "bridgeFlankRoute", REGULAR )
	Row( 3, 126, "reaper", 1, "rightStreet", REGULAR )
	Row( 3, 134, "legion", 1, "centerRouteLeft", HARD )
	Row( 3, 140, "mortar", 1, "centerRouteRight", HARD )

	Row( 4, 0, "nuke", 1, "centerRouteRight" )
	Row( 4, 4, "cloak", 1, "centerRouteRight" )
	Row( 4, 14, "ticks", 2, "rightStreet" )
	Row( 4, 30, "nuke", 1, "leftCanal" )
	Row( 4, 40, "spectres", 2, "centerRoute" )
	Row( 4, 54, "arc", 1, "bridgeFlankRoute" )
	Row( 4, 60, "tone", 1, "bridgeFlankRoute" )
	Row( 4, 76, "nuke", 2, "centerRoute" )
	Row( 4, 80, "cloak", 1, "centerRoute" )
	Row( 4, 92, "drones", 2, "rightStreet" )
	Row( 4, 104, "monarch", 1, "centerRouteLeft" )
	Row( 4, 116, "arc", 1, "leftStreet", REGULAR )
	Row( 4, 124, "nuke", 1, "rightStreet", REGULAR )
	Row( 4, 134, "reaper", 2, "leftStreet", HARD )
	Row( 4, 140, "nuke", 1, "bridgeFlankRoute", MASTER )

	Row( 5, 0, "stalkers", 2, "centerRoute" )
	Row( 5, 8, "mortar", 1, "bridgeFlankRoute" )
	Row( 5, 18, "reaper", 1, "leftStreet" )
	Row( 5, 30, "ronin", 1, "leftCanal" )
	Row( 5, 36, "arc", 1, "centerRouteLeft" )
	Row( 5, 50, "drones", 2, "rightStreet" )
	Row( 5, 58, "nuke", 1, "centerRouteRight" )
	Row( 5, 60, "cloak", 1, "centerRouteRight" )
	Row( 5, 74, "scorch", 1, "rightStreet" )
	Row( 5, 82, "ion", 1, "bridgeFlankRoute" )
	Row( 5, 94, "grunts", 3, "centerRoute" )
	Row( 5, 104, "mortar", 2, "bridgeFlankRoute" )
	Row( 5, 116, "reaper", 2, "centerRoute" )
	Row( 5, 128, "nuke", 2, "leftStreet" )
	Row( 5, 140, "legion", 1, "centerRouteRight" )
	Row( 5, 146, "arc", 1, "rightStreet", REGULAR )
	Row( 5, 154, "elite ronin", 1, "leftCanal", REGULAR )
	Row( 5, 162, "elite scorch", 1, "centerRouteLeft", HARD )
	Row( 5, 168, "reaper", 2, "rightStreet", HARD )
	Row( 5, 176, "nuke", 2, "centerRoute", MASTER )
}

// ---------------------------------------------------------------------------------------------
// Homestead
// ---------------------------------------------------------------------------------------------

void function Waves_Homestead()
{
	int REGULAR = eFDDifficultyLevel.NORMAL
	int HARD = eFDDifficultyLevel.HARD
	int MASTER = eFDDifficultyLevel.MASTER

	Row( 1, 0, "grunts", 1, "centerCaveGruntsOnly" )
	Row( 1, 6, "grunts", 2, "leftVillageInfantryOnly" )
	Row( 1, 24, "grunts", 2, "domeInfantryOnly" )
	Row( 1, 40, "spectres", 1, "watermillInfantryOnly" )
	Row( 1, 54, "tone", 1, "centerRouteLeft" )
	Row( 1, 70, "grunts", 2, "centerRouteRight" )
	Row( 1, 84, "legion", 1, "centerRouteRight" )
	Row( 1, 96, "spectres", 1, "leftVillageInfantryOnly" )
	Row( 1, 108, "northstar", 1, "rightWaterfall", REGULAR )
	Row( 1, 116, "stalkers", 2, "domeInfantryOnly", HARD )
	Row( 1, 122, "ion", 1, "leftVillageFar", HARD )

	Row( 2, 0, "drones", 2, "centerLeftRiver" )
	Row( 2, 10, "stalkers", 1, "domeInfantryOnly" )
	Row( 2, 26, "scorch", 1, "leftVillageFar" )
	Row( 2, 38, "drones", 2, "centerRightRiver" )
	Row( 2, 50, "spectres", 2, "watermillInfantryOnly" )
	Row( 2, 64, "reaper", 1, "centerRouteLeft" )
	Row( 2, 76, "ion", 1, "rightFlankLong" )
	Row( 2, 82, "cloak", 1, "rightFlankLong" )
	Row( 2, 96, "stalkers", 2, "leftVillageInfantryOnly" )
	Row( 2, 108, "drones", 2, "centerLeftRiver", REGULAR )
	Row( 2, 116, "reaper", 1, "rightWaterfall", REGULAR )
	Row( 2, 126, "ronin", 1, "leftVillageClose", HARD )
	Row( 2, 132, "reaper", 1, "centerRouteRight", HARD )

	Row( 3, 0, "mortar", 1, "rightFlankLong" )
	Row( 3, 8, "grunts", 2, "domeInfantryOnly" )
	Row( 3, 24, "arc", 1, "centerRouteRight" )
	Row( 3, 36, "ticks", 2, "leftVillageInfantryOnly" )
	Row( 3, 50, "mortar", 1, "leftFlankLong" )
	Row( 3, 60, "tone", 1, "centerRouteLeft" )
	Row( 3, 74, "arc", 1, "leftVillageFar" )
	Row( 3, 84, "stalkers", 2, "watermillInfantryOnly" )
	Row( 3, 98, "northstar", 1, "rightWaterfall" )
	Row( 3, 110, "ticks", 2, "centerRoute" )
	Row( 3, 120, "mortar", 1, "rightFlankLong", REGULAR )
	Row( 3, 128, "monarch", 1, "centerRouteRight", REGULAR )
	Row( 3, 138, "arc", 1, "rightWaterfall", HARD )
	Row( 3, 144, "mortar", 1, "leftFlankLong", HARD )

	Row( 4, 0, "reaper", 1, "leftVillageFar" )
	Row( 4, 8, "spectres", 2, "domeInfantryOnly" )
	Row( 4, 24, "nuke", 1, "centerRouteLeftLong" )
	Row( 4, 26, "cloak", 1, "centerRouteLeftLong" )
	Row( 4, 40, "drones", 2, "centerRightRiver" )
	Row( 4, 52, "nuke", 1, "centerRouteRightLong" )
	Row( 4, 62, "legion", 1, "leftFlankLong" )
	Row( 4, 76, "reaper", 1, "rightWaterfall" )
	Row( 4, 88, "stalkers", 2, "leftVillageInfantryOnly" )
	Row( 4, 100, "nuke", 2, "rightFlankLong" )
	Row( 4, 102, "cloak", 1, "rightFlankLong" )
	Row( 4, 116, "scorch", 1, "centerRouteRight" )
	Row( 4, 126, "nuke", 1, "centerRouteLeftLong", REGULAR )
	Row( 4, 136, "ronin", 2, "leftVillageClose", HARD )
	Row( 4, 144, "nuke", 1, "centerRouteRightLong", MASTER )

	Row( 5, 0, "grunts", 2, "centerCaveGruntsOnly" )
	Row( 5, 6, "drones", 2, "centerLeftRiver" )
	Row( 5, 20, "arc", 1, "centerRouteRightLong" )
	Row( 5, 28, "ion", 1, "centerRouteLeftLong" )
	Row( 5, 42, "mortar", 1, "leftFlankLong" )
	Row( 5, 52, "reaper", 1, "leftVillageFar" )
	Row( 5, 64, "nuke", 1, "rightFlankLong" )
	Row( 5, 66, "cloak", 1, "rightFlankLong" )
	Row( 5, 80, "stalkers", 3, "domeInfantryOnly" )
	Row( 5, 92, "tone", 1, "rightWaterfall" )
	Row( 5, 98, "legion", 1, "centerRouteLeft" )
	Row( 5, 110, "mortar", 2, "rightFlankLong" )
	Row( 5, 120, "reaper", 2, "centerRouteRight" )
	Row( 5, 132, "nuke", 2, "centerRouteLeftLong" )
	Row( 5, 144, "monarch", 1, "leftVillageFar" )
	Row( 5, 150, "arc", 1, "rightWaterfall", REGULAR )
	Row( 5, 158, "elite northstar", 1, "leftFlankLong", REGULAR )
	Row( 5, 164, "elite ion", 1, "centerRouteRight", HARD )
	Row( 5, 172, "reaper", 2, "leftVillageClose", HARD )
	Row( 5, 180, "nuke", 2, "rightFlankLong", MASTER )
}

// ---------------------------------------------------------------------------------------------
// Angel City
// ---------------------------------------------------------------------------------------------

void function Waves_AngelCity()
{
	int REGULAR = eFDDifficultyLevel.NORMAL
	int HARD = eFDDifficultyLevel.HARD
	int MASTER = eFDDifficultyLevel.MASTER

	Row( 1, 0, "grunts", 2, "centerCloseInfantry" )
	Row( 1, 12, "grunts", 1, "leftCloseInfantry01" )
	Row( 1, 28, "spectres", 1, "rightGarageInfantry" )
	Row( 1, 42, "grunts", 2, "centerFarInfantry" )
	Row( 1, 58, "ion", 1, "centerLeft" )
	Row( 1, 72, "stalkers", 1, "leftFarInfantry" )
	Row( 1, 84, "ronin", 1, "harbor" )
	Row( 1, 96, "grunts", 2, "centerCloseInfantry" )
	Row( 1, 108, "tone", 1, "rightFar01", REGULAR )
	Row( 1, 116, "spectres", 2, "centerFarInfantry", HARD )
	Row( 1, 122, "legion", 1, "centerGarage", HARD )

	Row( 2, 0, "ticks", 2, "centerCloseInfantry" )
	Row( 2, 10, "spectres", 1, "leftFarInfantry" )
	Row( 2, 26, "reaper", 1, "rightClose" )
	Row( 2, 40, "stalkers", 2, "rightGarageInfantry" )
	Row( 2, 54, "scorch", 1, "leftFarBridge" )
	Row( 2, 60, "cloak", 1, "leftFarBridge" )
	Row( 2, 74, "ticks", 2, "leftCloseInfantry01" )
	Row( 2, 88, "northstar", 1, "harborFar" )
	Row( 2, 100, "reaper", 1, "centerLeft" )
	Row( 2, 112, "arc", 1, "rightFar01", REGULAR )
	Row( 2, 120, "spectres", 2, "centerFarInfantry", REGULAR )
	Row( 2, 130, "tone", 1, "centerRight", HARD )
	Row( 2, 136, "arc", 1, "leftNearBridge", HARD )

	Row( 3, 0, "drones", 2, "centerLeft" )
	Row( 3, 8, "grunts", 2, "leftFarInfantry" )
	Row( 3, 24, "mortar", 1, "harborFar" )
	Row( 3, 36, "arc", 1, "rightGarage01" )
	Row( 3, 50, "stalkers", 2, "centerCloseInfantry" )
	Row( 3, 62, "legion", 1, "centerRight" )
	Row( 3, 74, "mortar", 1, "leftFarBridge" )
	Row( 3, 84, "drones", 2, "rightClose" )
	Row( 3, 98, "ronin", 1, "harborClose" )
	Row( 3, 110, "reaper", 1, "centerGarage" )
	Row( 3, 120, "mortar", 1, "harborFar", REGULAR )
	Row( 3, 128, "arc", 1, "centerLeft", REGULAR )
	Row( 3, 138, "ion", 1, "rightFar01", HARD )
	Row( 3, 144, "mortar", 1, "leftFarBridge", HARD )

	Row( 4, 0, "nuke", 1, "centerLeft" )
	Row( 4, 2, "cloak", 1, "centerLeft" )
	Row( 4, 14, "ticks", 2, "rightGarageInfantry" )
	Row( 4, 30, "nuke", 1, "rightFar01" )
	Row( 4, 42, "spectres", 2, "centerFarInfantry" )
	Row( 4, 56, "tone", 1, "leftFarBridge" )
	Row( 4, 66, "reaper", 1, "harborClose" )
	Row( 4, 80, "nuke", 2, "harborFar" )
	Row( 4, 82, "cloak", 1, "harborFar" )
	Row( 4, 96, "stalkers", 2, "leftCloseInfantry01" )
	Row( 4, 108, "monarch", 1, "centerRight" )
	Row( 4, 120, "nuke", 1, "centerGarage", REGULAR )
	Row( 4, 128, "northstar", 1, "leftNearBridge", REGULAR )
	Row( 4, 138, "reaper", 2, "rightClose", HARD )
	Row( 4, 146, "nuke", 1, "centerLeft", MASTER )

	Row( 5, 0, "grunts", 2, "centerCloseInfantry" )
	Row( 5, 6, "drones", 2, "harborClose" )
	Row( 5, 20, "scorch", 1, "centerLeft" )
	Row( 5, 30, "mortar", 1, "leftFarBridge" )
	Row( 5, 42, "reaper", 1, "rightClose" )
	Row( 5, 54, "arc", 1, "centerRight" )
	Row( 5, 60, "legion", 1, "centerGarage" )
	Row( 5, 74, "nuke", 1, "rightFar01" )
	Row( 5, 76, "cloak", 1, "rightFar01" )
	Row( 5, 90, "stalkers", 3, "centerFarInfantry" )
	Row( 5, 100, "mortar", 2, "harborFar" )
	Row( 5, 112, "ion", 1, "leftFarBridge" )
	Row( 5, 118, "reaper", 2, "centerLeft" )
	Row( 5, 130, "nuke", 2, "centerRight" )
	Row( 5, 142, "monarch", 1, "harborFar" )
	Row( 5, 150, "arc", 1, "rightGarage01", REGULAR )
	Row( 5, 158, "elite tone", 1, "centerLeft", REGULAR )
	Row( 5, 166, "elite legion", 1, "rightFar01", HARD )
	Row( 5, 172, "reaper", 2, "leftNearBridge", HARD )
	Row( 5, 180, "nuke", 2, "centerGarage", MASTER )
}

// ---------------------------------------------------------------------------------------------
// Everywhere else
// ---------------------------------------------------------------------------------------------

void function Waves_AnyMap()
{
	int REGULAR = eFDDifficultyLevel.NORMAL
	int HARD = eFDDifficultyLevel.HARD
	int MASTER = eFDDifficultyLevel.MASTER

	Row( 1, 0, "grunts", 2 )
	Row( 1, 16, "grunts", 2 )
	Row( 1, 34, "spectres", 1 )
	Row( 1, 52, "tone", 1 )
	Row( 1, 68, "stalkers", 1 )
	Row( 1, 84, "ion", 1 )
	Row( 1, 96, "grunts", 2 )
	Row( 1, 108, "ronin", 1, "", REGULAR )
	Row( 1, 118, "legion", 1, "", HARD )

	Row( 2, 0, "stalkers", 2 )
	Row( 2, 14, "ticks", 2 )
	Row( 2, 32, "scorch", 1 )
	Row( 2, 48, "spectres", 2 )
	Row( 2, 62, "reaper", 1 )
	Row( 2, 78, "northstar", 1 )
	Row( 2, 82, "cloak", 1 )
	Row( 2, 96, "ticks", 2 )
	Row( 2, 110, "arc", 1, "", REGULAR )
	Row( 2, 122, "reaper", 1, "", HARD )

	Row( 3, 0, "drones", 2 )
	Row( 3, 10, "grunts", 2 )
	Row( 3, 26, "arc", 1 )
	Row( 3, 42, "mortar", 1 )
	Row( 3, 56, "stalkers", 2 )
	Row( 3, 70, "legion", 1 )
	Row( 3, 84, "drones", 2 )
	Row( 3, 98, "reaper", 1 )
	Row( 3, 112, "mortar", 1, "", REGULAR )
	Row( 3, 124, "ronin", 1, "", HARD )

	Row( 4, 0, "nuke", 1 )
	Row( 4, 4, "cloak", 1 )
	Row( 4, 18, "spectres", 2 )
	Row( 4, 34, "mortar", 1 )
	Row( 4, 48, "nuke", 1 )
	Row( 4, 60, "tone", 1 )
	Row( 4, 74, "reaper", 1 )
	Row( 4, 90, "nuke", 2 )
	Row( 4, 106, "monarch", 1 )
	Row( 4, 118, "nuke", 1, "", REGULAR )
	Row( 4, 130, "reaper", 2, "", HARD )

	Row( 5, 0, "stalkers", 2 )
	Row( 5, 8, "drones", 2 )
	Row( 5, 22, "ion", 1 )
	Row( 5, 36, "arc", 1 )
	Row( 5, 50, "reaper", 1 )
	Row( 5, 64, "nuke", 1 )
	Row( 5, 68, "cloak", 1 )
	Row( 5, 82, "mortar", 2 )
	Row( 5, 96, "grunts", 3 )
	Row( 5, 108, "scorch", 1 )
	Row( 5, 120, "nuke", 2 )
	Row( 5, 134, "legion", 1 )
	Row( 5, 146, "elite tone", 1, "", REGULAR )
	Row( 5, 158, "reaper", 2, "", HARD )
	Row( 5, 168, "nuke", 2, "", MASTER )
}
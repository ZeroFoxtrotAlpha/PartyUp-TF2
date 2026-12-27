// PartyUp's Frontier Defense: the match.
//
// This file takes the place of Northstar's empty one, on the PC that hosts. The menus, the HUD and
// the shop are the game's and Northstar's own, so players don't need PartyUp to join in.
//
// A match is five waves. Between them there's time to buy and to get ready. When the Harvester
// falls, the same wave starts again, as often as the difficulty allows.

global function GamemodeFD_Init
global function RateSpawnpoints_FD

global function PUFD_State

// What the scripts share. It has to be here, because the game reads this file first.
global struct PUFD_Route
{
	string name
	array<vector> points // from where they land to the Harvester
}

global struct PUFD_Killer
{
	int id
	float share
}

global struct PUFD_Kind
{
	string name
	int id // what the game's own wave list shows it as
	string base
	string settings
	string target // the name the game's own scoreboard knows it by
	int size = 1 // how many come with one drop
	string who = "titan" // which routes it can take: titan, infantry or air
	int hull
	float near = 300.0 // how far from the Harvester it stands to attack
	float far = 900.0
	float power = 0.0 // what a second of shooting takes from the Harvester, for weapons that do nothing to a Titan's armor
}

global struct PUFD_Group
{
	float at // seconds after the wave began
	string kind
	int drops
	string route
}

struct PlayerStats
{
	int kills = 0
	int titanKills = 0
	int mortarKills = 0
	int batteries = 0
	int mvps = 0
	float damage = 0.0
	float waveDamage = 0.0
	float nearHarvester = 0.0
	bool diedThisWave = false
	bool gotTitan = false
	int money = -1 // what they had when they left, until they're back
	float meter = 0.0 // and how far their Titan was
}

struct
{
	int wave = 0 // counts from 0
	bool ended = false
	bool lost = false
	int state = 0
	int restarts = 0
	array<int> ids // what the game's wave list shows now
	table<string, PlayerStats> stats // by player id
} file

const float FIRST_BREAK = 30.0
const float READY_COUNTDOWN = 5.0
const float ANNOUNCE_TIME = 9.0
const float PAYOUT_TIME = 10.0
const int PAY_NO_DEATHS = 100
const int PAY_MVP = 100
const int PAY_FLAWLESS = 100
const int PAY_HELPED = 150

void function GamemodeFD_Init()
{
	PrecacheModel( MODEL_ATTRITION_BANK )
	PrecacheModel( MODEL_IMC_SHIELD_CAPTAIN ) // the only enemy the game doesn't load by itself

	PUFD_MapInit()
	PUFD_HarvesterInit()
	PUFD_EnemiesInit()
	PUFD_WavesInit()
	PUFD_ShopInit()

	SetRoundBased( true )
	SetTimerBased( false )
	SetShouldUseRoundWinningKillReplay( false )
	ClassicMP_ForceDisableEpilogue( true )
	ScoreEvent_SetupEarnMeterValuesForMixedModes()

	RegisterSignal( "PUFD_WaveLost" )

	AddCallback_OnClientConnecting( OnConnecting )
	AddCallback_OnClientConnected( OnConnected )
	AddCallback_OnClientDisconnected( OnDisconnected )
	AddCallback_OnPlayerRespawned( OnRespawned )
	AddCallback_OnPlayerKilled( OnPlayerDied )
	AddCallback_OnNPCKilled( OnEnemyKilled )
	AddDamageByCallback( "player", OnPlayerHits )
	AddCallback_EntitiesDidLoad( PrepareMap )
	AddCallback_GameStateEnter( eGameState.Prematch, OnPrematch )
	AddCallback_GameStateEnter( eGameState.Playing, OnPlaying )
	AddCallback_GameStateEnter( eGameState.WinnerDetermined, OnWinnerDetermined )
	AddClientCommandCallback( "FD_ToggleReady", ClientCommand_ToggleReady )
	AddClientCommandCallback( "FD_SetTutorialBit", ClientCommand_SetTutorialBit )
	PUFD_SetLostCallback( OnHarvesterLost )
	PUFD_SetHelpedCallback( OnHarvesterHelped )
}

// The closer to the Harvester, the better.
void function RateSpawnpoints_FD( int checkClass, array<entity> spawnpoints, int team, entity player )
{
	vector center = PUFD_HarvesterOrigin()
	foreach ( entity spawnpoint in spawnpoints )
	{
		float rating = 10.0 * GraphCapped( Distance2D( spawnpoint.GetOrigin(), center ), 600.0, 6000.0, 1.0, 0.0 )
		spawnpoint.CalculateRating( checkClass, team, rating, rating * 0.25 )
	}
}

// For the test kit, and for anyone who wants to know.
table function PUFD_State()
{
	entity harvester = PUFD_Harvester()
	return {
		wave = file.wave,
		waves = PUFD_WaveCount(),
		state = file.state,
		ended = file.ended,
		fighters = PUFD_FightersLeft(),
		coming = PUFD_StillComing(),
		takenOut = PUFD_TakenOut(),
		restarts = file.restarts,
		health = IsValid( harvester ) ? harvester.GetHealth() : 0,
		shield = IsValid( harvester ) ? harvester.GetShieldHealth() : 0
	}
}

void function PrepareMap()
{
	file.restarts = maxint( 0, GetCurrentPlaylistVarInt( "roundscorelimit", 3 ) - 1 )
	FD_SetNumAllowedRestarts( file.restarts )

	// Everybody comes in by dropship. A map without a place for one gets a plain start.
	bool dropship = false
	foreach ( entity start in GetEntArrayByClass_Expensive( "info_spawnpoint_dropship_start" ) )
	{
		if ( start.GetTeam() == TEAM_MILITIA && !GameModeRemove( start ) )
			dropship = true
	}
	if ( !dropship )
		ClassicMP_SetCustomIntro( ClassicMP_DefaultNoIntro_Setup, ClassicMP_DefaultNoIntro_GetLength() )
}

PlayerStats function StatsOf( entity player )
{
	string id = player.GetUID()
	if ( !( id in file.stats ) )
	{
		PlayerStats stats
		file.stats[ id ] <- stats
	}
	return file.stats[ id ]
}

// ---------------------------------------------------------------------------------------------
// Players
// ---------------------------------------------------------------------------------------------

// Everybody is on the same side.
void function OnConnecting( entity player )
{
	SetTeam( player, TEAM_MILITIA )
}

void function OnConnected( entity player )
{
	if ( player.GetTeam() != TEAM_MILITIA )
		SetTeam( player, TEAM_MILITIA )
	thread CatchUp( player )
}

// Somebody who loses the connection comes back to their own money, and their Titan is as far as it was.
void function OnDisconnected( entity player )
{
	if ( GetGameState() != eGameState.Playing || IsPrivateMatchSpectator( player ) )
		return
	PlayerStats stats = StatsOf( player )
	if ( BoostStoreEnabled() )
		stats.money = GetPlayerMoney( player )
	stats.meter = player.IsTitan() || IsValid( player.GetPetTitan() ) ? 0.0 : PlayerEarnMeter_GetOwnedFrac( player )
}

// Someone who comes in late sees the same as the others.
void function CatchUp( entity player )
{
	player.EndSignal( "OnDestroy" )
	PlayerStats stats = StatsOf( player )
	if ( stats.money >= 0 && BoostStoreEnabled() )
	{
		WaitFrame() // the shop starts everybody with nothing first
		SetMoneyForPlayer( player, maxint( stats.money, GetPlayerMoney( player ) ) )
	}
	stats.money = -1
	wait 2.0
	if ( GetGameState() != eGameState.Playing || file.ids.len() == 0 )
		return
	SendIds( player, "ServerCallback_FD_UpdateWaveInfo" )
	if ( file.state == WAVE_STATE_BREAK )
		Remote_CallFunction_NonReplay( player, "ServerCallback_FD_NotifyStoreOpen" )
}

void function OnRespawned( entity player )
{
	if ( GetGameState() == eGameState.Playing )
		thread GiveFirstTitan( player )
}

// Everybody starts with a Titan ready to call. The game empties the meter once more when the match begins,
// and it takes nothing until the player is really there.
void function GiveFirstTitan( entity player )
{
	PlayerStats stats = StatsOf( player )
	if ( ( stats.gotTitan && stats.meter <= 0.0 ) || IsPrivateMatchSpectator( player ) )
		return
	float full = stats.gotTitan ? stats.meter : 1.0
	stats.gotTitan = true
	stats.meter = 0.0
	player.EndSignal( "OnDestroy" )
	svGlobal.levelEnt.EndSignal( "GameStateChanged" )
	WaitFrame()
	float until = Time() + 15.0
	while ( !IsAlive( player ) || !PlayerEarnMeter_CanEarn( player ) )
	{
		if ( IsValid( player.GetPetTitan() ) || player.IsTitan() || Time() > until )
			return
		WaitFrame()
	}
	float add = ( full - PlayerEarnMeter_GetOwnedFrac( player ) ) / max( PlayerEarnMeter_GetPilotMultiplier(), 0.01 )
	if ( add > 0.0 )
		PlayerEarnMeter_AddEarnedAndOwned( player, add, add )
}

void function OnPlayerDied( entity player, entity attacker, var damageInfo )
{
	if ( GetGameState() != eGameState.Playing || file.state != WAVE_STATE_IN_PROGRESS )
		return
	StatsOf( player ).diedThisWave = true

	int alive = GetPlayerArrayOfTeam_Alive( TEAM_MILITIA ).len()
	if ( alive == 1 && GetPlayerArrayOfTeam( TEAM_MILITIA ).len() > 1 )
	{
		foreach ( entity last in GetPlayerArrayOfTeam_Alive( TEAM_MILITIA ) )
			PlayFactionDialogueToPlayer( "fd_onlyPlayerIsAlive", last )
	}
	else if ( alive > 1 )
		PlayFactionDialogueToTeam( "fd_singlePilotDown", TEAM_MILITIA )
}

entity function PlayerBehind( entity attacker )
{
	if ( !IsValid( attacker ) )
		return null
	if ( attacker.IsPlayer() )
		return attacker
	entity owner = attacker.GetBossPlayer()
	return IsValid( owner ) && owner.IsPlayer() ? owner : null
}

void function OnEnemyKilled( entity victim, entity attacker, var damageInfo )
{
	int kind = PUFD_KindOf( victim )
	entity player = PlayerBehind( attacker )
	if ( kind < 0 || !IsValid( player ) )
		return

	PlayerStats stats = StatsOf( player )
	stats.kills++
	int points = 1
	if ( victim.IsTitan() )
	{
		points = 5
		stats.titanKills++
		if ( kind == eFD_AITypeIDs.TITAN_MORTAR )
			stats.mortarKills++
	}
	else if ( kind == eFD_AITypeIDs.REAPER )
		points = 3
	else if ( kind == eFD_AITypeIDs.STALKER )
		points = 2
	Score( player, PGS_ASSAULT_SCORE, points )
}

// The scoreboard's Total is Combat and Support together.
void function Score( entity player, int column, int points )
{
	player.AddToPlayerGameStat( column, points )
	player.AddToPlayerGameStat( PGS_DETONATION_SCORE, points )
}

void function OnPlayerHits( entity victim, var damageInfo )
{
	entity player = DamageInfo_GetAttacker( damageInfo )
	if ( PUFD_KindOf( victim ) < 0 || !IsValid( player ) || !player.IsPlayer() )
		return
	float damage = min( DamageInfo_GetDamage( damageInfo ), float( victim.GetHealth() + victim.GetShieldHealth() ) )
	PlayerStats stats = StatsOf( player )
	stats.damage += damage
	stats.waveDamage += damage
	PUFD_SawFighting()
}

void function OnHarvesterHelped( entity player, bool battery )
{
	if ( !IsValid( player ) )
		return
	if ( battery )
		StatsOf( player ).batteries++
	Score( player, PGS_DEFENSE_SCORE, 5 )
	PUFD_Pay( player, "FDShieldHarvester", battery ? PAY_HELPED : 0 )
}

bool function ClientCommand_ToggleReady( entity player, array<string> args )
{
	if ( args.len() < 1 || file.state != WAVE_STATE_BREAK )
		return true
	bool ready = args[ 0 ] == "true" || args[ 0 ] == "1"
	if ( ready == player.GetPlayerNetBool( "FD_readyForNextWave" ) )
		return true
	player.SetPlayerNetBool( "FD_readyForNextWave", ready )
	if ( ready )
		MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_PlayerReady, null, player )
	return true
}

// The game's own hints remember what they told you.
bool function ClientCommand_SetTutorialBit( entity player, array<string> args )
{
	if ( args.len() < 1 )
		return true
	// Compared as text, because anybody can type anything here, and not everything is a number.
	for ( int bit = 0; bit <= 30; bit++ )
	{
		if ( args[ 0 ] != string( bit ) )
			continue
		int known = player.GetPersistentVarAsInt( "fdTutorialBits" )
		player.SetPersistentVar( "fdTutorialBits", known | ( 1 << bit ) )
	}
	return true
}

bool function EverybodyIsReady()
{
	array<entity> players = GetPlayerArrayOfTeam( TEAM_MILITIA )
	int asked = 0
	foreach ( entity player in players )
	{
		if ( IsPrivateMatchSpectator( player ) )
			continue
		asked++
		if ( !player.GetPlayerNetBool( "FD_readyForNextWave" ) )
			return false
	}
	return asked > 0
}

// ---------------------------------------------------------------------------------------------
// The match
// ---------------------------------------------------------------------------------------------

void function SetWaveState( int state )
{
	file.state = state
	SetGlobalNetInt( "FD_waveState", state )
	SetGlobalNetBool( "FD_waveActive", state == WAVE_STATE_IN_PROGRESS )
}

void function OnPrematch()
{
	if ( !PUFD_MapHasHarvester() )
		return
	file.lost = false
	SetWaveState( WAVE_STATE_NONE )
	SetGlobalNetInt( "FD_totalWaves", PUFD_WaveCount() )
	SetGlobalNetInt( "FD_currentWave", file.wave )
	PUFD_HarvesterBuild()
	PUFD_ShopBuild()
	foreach ( entity player in GetPlayerArray() )
	{
		StatsOf( player ).gotTitan = false
		player.SetPlayerNetBool( "FD_readyForNextWave", false )
	}
}

void function OnPlaying()
{
	if ( !PUFD_MapHasHarvester() )
	{
		SetWinner( TEAM_IMC )
		return
	}
	PUFD_HarvesterStart()
	PUFD_GiveMoneyBack()
	thread Match()
	thread TimeNearHarvester()
}

void function TimeNearHarvester()
{
	svGlobal.levelEnt.EndSignal( "RoundEnd" )
	while ( GetGameState() == eGameState.Playing )
	{
		wait 1.0
		foreach ( entity player in GetPlayerArray_Alive() )
		{
			if ( Distance( player.GetOrigin(), PUFD_HarvesterOrigin() ) < 1200 )
				StatsOf( player ).nearHarvester += 1.0
		}
	}
}

void function Match()
{
	WaitFrame() // the state's own signal comes after this
	foreach ( entity player in GetPlayerArray() )
		thread GiveFirstTitan( player )
	svGlobal.levelEnt.EndSignal( "RoundEnd" )
	svGlobal.levelEnt.EndSignal( "PUFD_WaveLost" )
	svGlobal.levelEnt.EndSignal( "GameStateChanged" )

	bool again = GetRoundsPlayed() > 0
	bool first = true
	if ( again )
		Say( file.restarts == 0 ? "fd_waveRedoFinal" : "fd_waveRestart" )
	else
		Say( FD_GetDifficultyLevel() == eFDDifficultyLevel.EASY ? "fd_introEasy" : ( FD_GetDifficultyLevel() == eFDDifficultyLevel.NORMAL ? "fd_introMedium" : "fd_introHard" ) )

	while ( file.wave < PUFD_WaveCount() )
	{
		SetGlobalNetInt( "FD_currentWave", file.wave )
		array<PUFD_Group> groups = PUFD_BuildWave( file.wave, GetPlayerArrayOfTeam( TEAM_MILITIA ).len() )
		file.ids = PUFD_WaveIds( groups )
		PUFD_ShowWave( groups )

		waitthread Break( first )
		first = false

		PUFD_RememberMoney()
		foreach ( entity player in GetPlayerArray() )
		{
			PlayerStats stats = StatsOf( player )
			stats.diedThisWave = false
			stats.waveDamage = 0.0
		}
		// Somebody may have joined or left while there was time to buy.
		groups = PUFD_BuildWave( file.wave, GetPlayerArrayOfTeam( TEAM_MILITIA ).len() )
		file.ids = PUFD_WaveIds( groups )

		waitthread Announce( groups )
		PUFD_ShowWave( groups )
		SetWaveState( WAVE_STATE_IN_PROGRESS )
		PUFD_HarvesterGuard( false )
		print( "PartyUp: wave " + ( file.wave + 1 ) + " of " + PUFD_WaveCount() + " began" )
		waitthread PUFD_RunWave( groups )
		PUFD_HarvesterGuard( true )
		print( "PartyUp: wave " + ( file.wave + 1 ) + " of " + PUFD_WaveCount() + " is beaten, Harvester at " + PUFD_Harvester().GetHealth() )

		SetWaveState( WAVE_STATE_COMPLETE )
		file.wave++
		if ( file.wave >= PUFD_WaveCount() )
			break
		waitthread Payout()
	}

	Say( "fd_matchVictory" )
	MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_AnnounceWaveEnd )
	wait 4.0
	thread EndMatch( TEAM_MILITIA ) // on its own: the new state stops this thread, and that would cut it off halfway
}

void function Say( string line )
{
	PlayFactionDialogueToTeam( line, TEAM_MILITIA )
}

// Time to buy things and get ready. Ends early when everybody says they are.
void function Break( bool first )
{
	bool shop = file.wave > 0
	float length = shop ? GetCurrentPlaylistVarFloat( "fd_wave_buy_time", 60.0 ) : FIRST_BREAK
	float end = Time() + length
	SetWaveState( WAVE_STATE_BREAK )
	SetGlobalNetTime( "FD_nextWaveStartTime", end )
	foreach ( entity player in GetPlayerArray() )
		player.SetPlayerNetBool( "FD_readyForNextWave", false )
	SendIdsToAll( "ServerCallback_FD_AnnouncePreParty" )

	OnThreadEnd(
		function() : ()
		{
			PUFD_ShopClose()
			foreach ( entity player in GetPlayerArray() )
				player.SetPlayerNetBool( "FD_readyForNextWave", false )
		}
	)

	if ( shop )
		PUFD_ShopOpen()
	foreach ( entity player in GetPlayerArray() )
		Remote_CallFunction_NonReplay( player, "ServerCallback_FD_NotifyStoreOpen" )

	bool closing = false
	bool nagged = false
	while ( Time() < end )
	{
		wait 0.2
		if ( !closing && end - Time() > READY_COUNTDOWN && EverybodyIsReady() )
		{
			end = Time() + READY_COUNTDOWN
			SetGlobalNetTime( "FD_nextWaveStartTime", end )
		}
		if ( !nagged && !first && end - Time() < length * 0.4 && !EverybodyIsReady() )
		{
			nagged = true
			Say( "fd_playerNeedsToReadyUp" )
		}
		if ( !closing && end - Time() <= 4.2 )
		{
			closing = true
			MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_StoreClosing )
		}
	}
}

void function Announce( array<PUFD_Group> groups )
{
	SetWaveState( WAVE_STATE_INCOMING )
	SendIdsToAll( "ServerCallback_FD_ClearPreParty", false )
	SendIdsToAll( "ServerCallback_FD_UpdateWaveInfo" )
	if ( file.wave == 0 )
		Say( "fd_firstWaveStartPrefix" )
	else if ( file.wave == PUFD_WaveCount() - 1 )
		Say( "fd_finalWaveStartPrefix" )
	else
		Say( "fd_newWaveStartPrefix" )
	MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_AnnounceWaveStart )
	wait 4.0
	string line = WaveLine( groups )
	if ( line != "" )
		Say( line )
	wait ANNOUNCE_TIME - 4.0
}

// What the faction leader warns about: the most special thing in this wave.
string function WaveLine( array<PUFD_Group> groups )
{
	array<int> ids
	foreach ( PUFD_Group group in groups )
		ids.append( PUFD_FindKind( group.kind ).id )
	bool nuke = ids.contains( eFD_AITypeIDs.TITAN_NUKE )
	bool mortar = ids.contains( eFD_AITypeIDs.TITAN_MORTAR )
	bool arc = ids.contains( eFD_AITypeIDs.TITAN_ARC )
	bool cloak = ids.contains( eFD_AITypeIDs.DRONE_CLOAK )
	if ( nuke && mortar && arc )
		return "fd_waveComboMultiMix"
	if ( nuke && mortar )
		return "fd_waveComboNukeMortar"
	if ( arc && mortar )
		return "fd_waveComboArcMortar"
	if ( arc && nuke )
		return "fd_waveComboArcNuke"
	if ( nuke && cloak )
		return "fd_waveComboNukeCloak"
	if ( nuke )
		return "fd_waveTypeTitanNuke"
	if ( mortar )
		return "fd_waveTypeTitanMortar"
	if ( arc )
		return "fd_waveTypeTitanArc"
	if ( ids.contains( eFD_AITypeIDs.REAPER ) )
		return "fd_waveTypeReapers"
	if ( ids.contains( eFD_AITypeIDs.STALKER ) )
		return "fd_waveTypeStalkers"
	if ( ids.contains( eFD_AITypeIDs.TICK ) )
		return "fd_waveTypeTicks"
	if ( ids.contains( eFD_AITypeIDs.TITAN ) )
		return "fd_waveTypeTitanReg"
	return "fd_waveTypeInfantry"
}

// What the wave was worth.
void function Payout()
{
	MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_AnnounceWaveEnd )
	bool flawless = PUFD_HarvesterUnhurt()
	Say( flawless ? "fd_waveRecapPerfect" : "fd_waveVictory" )
	wait 3.0
	MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_NotifyWaveBonusIncoming )
	wait 1.5

	int pay = GetCurrentPlaylistVarInt( "fd_money_per_round", 700 )
	entity best = null
	float most = 0.0
	foreach ( entity player in GetPlayerArrayOfTeam( TEAM_MILITIA ) )
	{
		PlayerStats stats = StatsOf( player )
		if ( stats.waveDamage > most )
		{
			most = stats.waveDamage
			best = player
		}
	}
	if ( IsValid( best ) )
		StatsOf( best ).mvps++

	foreach ( entity player in GetPlayerArrayOfTeam( TEAM_MILITIA ) )
	{
		if ( IsPrivateMatchSpectator( player ) )
			continue
		PlayerStats stats = StatsOf( player )
		PUFD_Pay( player, "FDTeamWave", pay )
		if ( !stats.diedThisWave )
			PUFD_Pay( player, "FDDidntDie", PAY_NO_DEATHS )
		if ( player == best )
			PUFD_Pay( player, "FDWaveMVP", PAY_MVP )
		if ( flawless )
			PUFD_Pay( player, "FDTeamFlawlessWave", PAY_FLAWLESS )
		if ( IsValid( best ) )
			Remote_CallFunction_NonReplay( player, "ServerCallback_FD_NotifyMVP", best.GetEncodedEHandle() )
		PlayerEarnMeter_AddOwnedFrac( player, 0.3 )
	}
	// Whoever joins later starts with what the others already earned.
	if ( BoostStoreEnabled() )
		SetJoinInProgressBonus( pay )

	PUFD_HarvesterRefill()
	wait PAYOUT_TIME - 4.5
}

void function OnHarvesterLost()
{
	if ( GetGameState() != eGameState.Playing || file.ended || file.lost )
		return
	file.lost = true
	svGlobal.levelEnt.Signal( "PUFD_WaveLost" )
	print( "PartyUp: the Harvester fell in wave " + ( file.wave + 1 ) + ", restarts left: " + file.restarts )
	ShowKillers()

	if ( file.restarts <= 0 )
	{
		thread LoseMatch()
		return
	}
	file.restarts--
	FD_DecrementRestarts()
	MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_WaveRestart )
	SetWinner( TEAM_IMC )
}

void function LoseMatch()
{
	Say( "fd_matchDefeat" )
	wait 2.0
	EndMatch( TEAM_IMC )
}

// The hint after losing: which enemies did the damage.
void function ShowKillers()
{
	array<PUFD_Killer> killers = PUFD_HarvesterKillers()
	array<int> ids = [ -1, -1, -1 ]
	array<float> shares = [ 0.0, 0.0, 0.0 ]
	for ( int i = 0; i < 3 && i < killers.len(); i++ )
	{
		ids[ i ] = killers[ i ].id
		shares[ i ] = killers[ i ].share
	}
	foreach ( entity player in GetPlayerArray() )
		Remote_CallFunction_NonReplay( player, "ServerCallback_FD_DisplayHarvesterKiller", file.restarts, -1, ids[ 0 ], shares[ 0 ], ids[ 1 ], shares[ 1 ], ids[ 2 ], shares[ 2 ] )
}

// Won or lost for good. Until now the match went in rounds, so that a lost wave could start again.
void function EndMatch( int winner )
{
	if ( file.ended )
		return
	file.ended = true
	PUFD_HarvesterGuard( true )
	int score = maxint( GameRules_GetTeamScore( TEAM_IMC ), GameRules_GetTeamScore( TEAM_MILITIA ) ) + 1
	GameRules_SetTeamScore( winner, score )
	GameRules_SetTeamScore2( winner, score )
	SetRoundBased( false )
	foreach ( entity player in GetPlayerArray() )
	{
		player.SetPersistentVar( "lastFDDifficulty", FD_GetDifficultyLevel() )
		player.SetPersistentVar( "lastFDTitanRef", GetActiveTitanLoadout( player ).titanClass )
	}
	print( winner == TEAM_MILITIA ? "PartyUp: Frontier Defense is won" : "PartyUp: Frontier Defense is lost" )
	SetWinner( winner )
}

void function OnWinnerDetermined()
{
	if ( file.ended )
		thread ShowResults()
}

void function ShowResults()
{
	wait 4.5
	float end = Time() + 9.0
	foreach ( entity player in GetPlayerArray() )
	{
		foreach ( entity other in GetPlayerArrayOfTeam( TEAM_MILITIA ) )
		{
			PlayerStats stats = StatsOf( other )
			int award = 7 // damage dealt
			float value = stats.damage
			if ( stats.mvps > 0 )
			{
				award = 12
				value = float( stats.mvps )
			}
			else if ( stats.titanKills > 0 )
			{
				award = 13
				value = float( stats.titanKills )
			}
			else if ( stats.batteries > 0 )
			{
				award = 0
				value = float( stats.batteries )
			}
			else if ( stats.nearHarvester > 60.0 && stats.damage < 5000.0 )
			{
				award = 8
				value = stats.nearHarvester
			}
			Remote_CallFunction_NonReplay( player, "ServerCallback_UpdateGameStats", other.GetEncodedEHandle(), award, value, GetPersistentSpawnLoadoutIndex( other, "titan" ) )
		}
		Remote_CallFunction_NonReplay( player, "ServerCallback_ShowGameStats", end )
	}
}

// ---------------------------------------------------------------------------------------------
// The game's own wave list
// ---------------------------------------------------------------------------------------------

void function SendIds( entity player, string what )
{
	array<int> i = file.ids
	Remote_CallFunction_NonReplay( player, what, i[ 0 ], i[ 1 ], i[ 2 ], i[ 3 ], i[ 4 ], i[ 5 ], i[ 6 ], i[ 7 ], i[ 8 ] )
}

void function SendIdsToAll( string what, bool withIds = true )
{
	foreach ( entity player in GetPlayerArray() )
	{
		if ( withIds )
			SendIds( player, what )
		else
			Remote_CallFunction_NonReplay( player, what )
	}
}
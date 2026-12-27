untyped
// Split screen: tells the plugin when a match is over, puts the HUD where it belongs when your picture gets
// another size, and has what the menus can't find out by themselves.

global function PartyUp_CouchClientInit
global function PartyUp_CouchMenuModels

const float COUCH_CLIENT_TICK = 0.1
const float COUCH_CLIENT_SAY = 0.5
const float COUCH_WAITING_FADES = 0.7 // the match's own waiting screen takes this long to go
const float COUCH_ROOM_TICK = 0.5
const float COUCH_HUD_FITS = 1.6 // the narrowest picture the game's HUD is made for: 16:10

void function PartyUp_CouchClientInit()
{
	if ( !PU_Complete() )
		return
	if ( PU_Split( "" ).seat != 1 )
		thread PartyUp_CouchName()
	if ( IsLobby() )
		AddServerToClientStringCommandCallback( "partyup_for", PartyUp_CouchAnswer )
	else
	{
		thread PartyUp_CouchClientThink()
		thread PartyUp_CouchHud()
	}
	thread PartyUp_CouchRoom()
}

// All games on this screen share one graphics card. When it's too much for it, the hidden copies get less for
// textures and leave out shadows, and with three or four players yours can get less for textures too
// (plugin/src/split/room.rs). That only happens while nobody is looking: in the lobby, before the match
// starts, or until the next respawn. When the screen is one again, yours comes back right away.
void function PartyUp_CouchRoom()
{
	for ( ;; )
	{
		wait COUCH_ROOM_TICK
		table room = PU_Split( "room" )
		if ( room.now != true && !IsLobby() && GetGameState() >= eGameState.Playing && IsValid( GetLocalClientPlayer() ) && IsAlive( GetLocalClientPlayer() ) )
			continue
		int textures = expect int( room.textures )
		if ( textures > 0 && GetConVarInt( "stream_memory" ) != textures )
		{
			SetConVarInt( "stream_memory", textures )
			printt( "[Party] Textures get " + textures / 1000 + " MB now." )
		}
		foreach ( i, setting in expect array( room.shadows ) ) // the sun's, and everybody else's
		{
			string name = i == 0 ? "csm_enabled" : "shadow_enable"
			if ( GetConVarInt( name ) != setting )
				SetConVarInt( name, expect int( setting ) )
		}
	}
}

// A new picture size starts the menus over, and they forget if this map has the Pilot and the Titan that
// stand behind the pause menu.
void function PartyUp_CouchMenuModels()
{
	RunUIScript( "UpdateUIMapSupportsMenuModels", clGlobal.mapSupportsMenuModels )
}

// In a part of the screen that's higher than that, the HUD gets smaller until all of it is in the picture.
// The game sets its size again at every spawn, so this keeps at it.
void function PartyUp_CouchHud()
{
	bool narrow = false
	for ( ;; )
	{
		float[2] size = GetScreenSize()
		float fits = min( size[ 0 ] / size[ 1 ] / COUCH_HUD_FITS, 1.0 )
		bool now = fits < 0.99
		if ( now || narrow )
		{
			if ( !now )
				fits = 1.0
			RuiTopology_UpdateSphereArcs( clGlobal.topoCockpitHud, COCKPIT_RUI_WIDTH * fits, COCKPIT_RUI_HEIGHT * fits, COCKPIT_RUI_SUBDIV )
			RuiTopology_UpdateSphereArcs( clGlobal.topoCockpitHudPermanent, COCKPIT_RUI_WIDTH * fits, COCKPIT_RUI_HEIGHT * fits, COCKPIT_RUI_SUBDIV )
		}
		narrow = now
		if ( narrow )
			WaitFrame()
		else
			wait COUCH_CLIENT_TICK
	}
}

// The match knows whose loadouts are changed from here on (server/sv_partyup_couch.nut). The menus read
// the answer from a setting.
void function PartyUp_CouchAnswer( array<string> args )
{
	SetConVarString( "party_couch_for", args.len() == 1 ? args[ 0 ] : "" )
}

// What this match calls the player of a hidden copy: player one's menu finds them in the team list by it.
void function PartyUp_CouchName()
{
	while ( !IsValid( GetLocalClientPlayer() ) || GetLocalClientPlayer().GetPlayerName() == "" )
		wait COUCH_CLIENT_TICK
	SetConVarString( "party_couch_name", GetLocalClientPlayer().GetPlayerName() )
}

void function PartyUp_CouchClientThink()
{
	float[2] size = GetScreenSize()
	bool over = false
	float inside = GetGameState() <= eGameState.WaitingForPlayers ? -1.0 : Time() // since when, or not yet
	float said = -1.0
	for ( ;; )
	{
		wait COUCH_CLIENT_TICK
		// The match waits for everybody behind a black screen. That's nothing to split the screen for. It's
		// said more than once, because the plugin forgets it whenever a map loads.
		if ( inside < 0.0 && GetGameState() > eGameState.WaitingForPlayers )
			inside = Time() + COUCH_WAITING_FADES
		if ( inside >= 0.0 && Time() >= inside && Time() - said >= COUCH_CLIENT_SAY )
		{
			said = Time()
			PU_Split( "in" )
		}
		float[2] now = GetScreenSize()
		if ( now[ 0 ] != size[ 0 ] || now[ 1 ] != size[ 1 ] )
		{
			size = now
			PartyUp_NewScreenSize( now[ 0 ], now[ 1 ] )
		}
		// The results are for everybody, and so is the way back to the lobby.
		if ( !over && GetGameState() >= eGameState.Postmatch )
		{
			over = true
			PU_Split( "over" )
		}
	}
}

// The game measures the screen once, when a map loads. After that, a new size empties the scoreboard: its
// names, pictures and rows are only filled in when it's set up.
void function PartyUp_NewScreenSize( float width, float height )
{
	RuiTopology_UpdatePos( clGlobal.topoFullScreen, <0, 0, 0>, <width, 0, 0>, <0, height, 0> )
	MainHud_UpdateCockpitRui()
	level.screenSize = Hud.GetScreenSize()
	level.aspectRatioScale = min( ( width / height ) / ( 16.0 / 9.0 ), 1.0 )
	entity player = GetLocalClientPlayer()
	if ( IsValid( player ) && "voiceHUDArray" in player.cv ) // the game has set it up once already
	{
		clGlobal.initScoreboardFunc()
		InitVoiceHUD( player )
		InitChatHUD()
	}
	printt( "[Party] The picture is " + width + "x" + height + " now." )
}

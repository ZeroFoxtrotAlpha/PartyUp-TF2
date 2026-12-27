untyped
// The settings the PartyUp Manager has, too. Change one here and the Manager follows, or the other
// way round, even while both are open. The plugin keeps them in a file both can read (shared.rs).

global function PartyUp_SharedInit
global function PartyUp_SharedThink

const float SHARED_LOOK = 2.0

struct SharedSetting
{
	string name // in the file
	string convar
	array<string> values // what 0, 1 and 2 are called in the file
	string known // what it was when both were last the same, "" before the first look
}

struct
{
	array<SharedSetting> settings
	float lookAt = 0.0
} file

// Called before the pages are made, because one of these picks their size.
void function PartyUp_SharedInit()
{
	if ( file.settings.len() > 0 )
		return
	PartyUp_ShareSetting( "LargeLayout", "party_large", [ "auto", "on", "off" ] )
	PartyUp_ShareSetting( "StreamerMode", "party_streamer", [ "off", "on" ] )
}

void function PartyUp_ShareSetting( string name, string convar, array<string> values )
{
	SharedSetting setting
	setting.name = name
	setting.convar = convar
	setting.values = values
	file.settings.append( setting )
	PartyUp_SharedLook( setting )
}

// The file goes first if both changed, and when the game starts.
void function PartyUp_SharedLook( SharedSetting setting )
{
	string there = PU_Shared( setting.name )
	string here = setting.values[ minint( maxint( GetConVarInt( setting.convar ), 0 ), setting.values.len() - 1 ) ]
	if ( setting.values.contains( there ) && there != setting.known )
	{
		SetConVarInt( setting.convar, setting.values.find( there ) )
		setting.known = there
	}
	else if ( here != setting.known )
	{
		// What nobody has picked yet doesn't have to be in the file.
		if ( setting.known != "" || here != setting.values[ 0 ] )
			PU_Shared( setting.name, here )
		setting.known = here
	}
}

void function PartyUp_SharedThink()
{
	if ( fabs( Time() - file.lookAt ) < SHARED_LOOK )
		return
	file.lookAt = Time()
	foreach ( setting in file.settings )
		PartyUp_SharedLook( setting )
}

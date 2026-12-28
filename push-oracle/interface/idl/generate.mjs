// Generates atlas_push_oracle.json, the Codama IDL of the Atlas Push Oracle
// program, describing the layouts in the interface crate. Run `just generate-push-oracle-idl`.
// `tests/idl.rs` checks the result against the interface constants.

import { writeFileSync } from 'node:fs';
import {
  accountNode, argumentValueNode, arrayTypeNode, booleanTypeNode, bytesTypeNode,
  constantPdaSeedNodeFromString, createFromRoot, definedTypeLinkNode, definedTypeNode,
  errorNode, fieldDiscriminatorNode, fixedCountNode, fixedSizeTypeNode,
  instructionAccountNode, instructionArgumentNode, instructionNode,
  instructionRemainingAccountsNode, numberTypeNode, numberValueNode, pdaLinkNode, pdaNode,
  pdaSeedValueNode, pdaValueNode, prefixedCountNode, programIdValueNode, programNode,
  publicKeyTypeNode, publicKeyValueNode, rootNode, sizePrefixTypeNode, stringTypeNode,
  structFieldTypeNode, structTypeNode, variablePdaSeedNode,
} from 'codama';

// The same address as `program_id::ID` in the interface crate.
const PROGRAM_ID = 'At1asKartCeRPxYX2yYJCaxdvByLYUAomW8ij2K2NU7';
const u8 = () => numberTypeNode('u8');
// Raw 4 bytes: tools decoding Codama IDLs may ignore a big-endian number format.
const feedIdType = () => fixedSizeTypeNode(bytesTypeNode(), 4);
const u48 = () => fixedSizeTypeNode(bytesTypeNode(), 6);
const pk = () => publicKeyTypeNode();

const discriminatorField = (value) =>
  structFieldTypeNode({ name: 'discriminator', type: u8(), defaultValue: numberValueNode(value), defaultValueStrategy: 'omitted' });
const discriminatorArg = (value) =>
  instructionArgumentNode({ name: 'discriminator', type: u8(), defaultValue: numberValueNode(value), defaultValueStrategy: 'omitted' });
const sysvar = (name, address, docs) =>
  instructionAccountNode({ name, isWritable: false, isSigner: false, docs, defaultValue: publicKeyValueNode(address) });
const configAccount = (isWritable) =>
  instructionAccountNode({ name: 'config', isWritable, isSigner: false, docs: ['Config PDA.'], defaultValue: pdaValueNode(pdaLinkNode('config')) });
const systemProgram = () =>
  instructionAccountNode({ name: 'systemProgram', isWritable: false, isSigner: false, docs: ['System Program.'], defaultValue: publicKeyValueNode('11111111111111111111111111111111', 'systemProgram') });

const setRole = (name, tag, role) => instructionNode({
  name,
  docs: [`Adds a ${role} if \`enabled\` is true, removes it otherwise. Signed by the Owner.`],
  discriminators: [fieldDiscriminatorNode('discriminator')],
  accounts: [
    instructionAccountNode({ name: 'owner', isWritable: false, isSigner: true, docs: ['Owner.'] }),
    configAccount(true),
  ],
  arguments: [
    discriminatorArg(tag),
    instructionArgumentNode({ name: 'target', type: pk(), docs: [`Address to add or remove as a ${role}.`] }),
    instructionArgumentNode({ name: 'enabled', type: booleanTypeNode(), docs: ['true to add, false to remove.'] }),
  ],
});

const errors = [
  ['invalidInstruction', 'Unknown instruction tag, or empty instruction data.'],
  ['invalidInstructionDataLength', 'Instruction data length does not match the instruction.'],
  ['invalidAccountCount', 'Number of accounts does not match the instruction.'],
  ['missingSignature', 'A required signer did not sign.'],
  ['accountNotWritable', 'An account that must be writable is not.'],
  ['invalidSystemProgram', 'The account passed as the System Program has the wrong address.'],
  ['invalidProgramAccount', "The Program account's address is not this program's ID."],
  ['invalidProgramDataAddress', 'The ProgramData account is not the one recorded in the Program account.'],
  ['programNotUpgradeable', 'The program has no upgrade authority.'],
  ['notUpgradeAuthority', "The signer is not the program's upgrade authority."],
  ['invalidConfigAddress', 'The Config account is not the canonical Config PDA.'],
  ['alreadyInitialized', 'The Config account already exists.'],
  ['invalidEnabledFlag', 'The enabled flag is neither 0 nor 1.'],
  ['zeroAddressNotAllowed', 'The all-zero address cannot be the Owner, an Admin or a Reporter.'],
  ['invalidConfigAccount', 'The Config account has the wrong owner, length or discriminator.'],
  ['notOwner', 'The signer is not the Owner recorded in Config.'],
  ['roleAlreadyAssigned', 'The address already holds this role.'],
  ['roleCapacityFull', 'All slots of this role are taken.'],
  ['roleNotFound', 'The address does not hold this role.'],
  ['newOwnerIsCurrentOwner', 'The new Owner is already the Owner.'],
  ['descriptionTooLong', 'The description is longer than 16 bytes.'],
  ['notAdmin', 'The signer is not an Admin.'],
  ['invalidFeedAddress', 'The Feed account is not the canonical Feed PDA of the feed ID.'],
  ['feedAlreadyExists', 'The Feed account already exists.'],
  ['feedClosed', 'The feed is closed and cannot be created, updated or closed again.'],
  ['notReporter', 'The signer is not a Reporter.'],
  ['invalidFeedOwner', 'The account passed as a Feed is not owned by this program.'],
  ['feedIdMismatch', "An update entry's feed ID differs from the one stored in the Feed account."],
  ['staleTimestamp', "An update entry's aggregated timestamp is not after the stored one."],
  ['timestampTooFarInFuture', "An update entry's aggregated timestamp is at least 60 seconds after the Clock time."],
  ['invalidClockSysvar', 'The account passed as the Clock sysvar has the wrong address.'],
  ['invalidUpdateCount', 'The update count is 0 or does not match the instruction data length.'],
  ['invalidFeedDataLength', "The Feed account is owned by this program but has neither a Feed's nor a closed record's length."],
  ['invalidRecipient', 'The refund recipient is owned by this program, like the Config or a Feed.'],
  ['invalidRentSysvar', 'The account passed as the Rent sysvar has the wrong address.'],
  ['invalidFeedDiscriminator', "The account passed as a Feed has a Feed's or closed record's length but the wrong discriminator."],
].map(([name, message], code) => errorNode({ name, code, message }));

const program = programNode({
  name: 'atlasPushOracle',
  publicKey: PROGRAM_ID,
  version: '1.0.0',
  docs: ['Atlas Push Oracle: batch-updated price feeds stored in per-feed PDAs.'],
  pdas: [
    pdaNode({ name: 'config', docs: ['The single Config PDA.'], seeds: [constantPdaSeedNodeFromString('utf8', 'config')] }),
    pdaNode({ name: 'feed', docs: ['Feed PDA of a feed ID, seeded by its 4 raw bytes.'], seeds: [variablePdaSeedNode('feedId', feedIdType(), ['Feed ID.'])] }),
  ],
  accounts: [
    accountNode({
      name: 'config',
      docs: ['Roles of the program.'],
      size: 803,
      pda: pdaLinkNode('config'),
      discriminators: [fieldDiscriminatorNode('discriminator')],
      data: structTypeNode([
        discriminatorField(2),
        structFieldTypeNode({ name: 'reporterCount', type: u8(), docs: ['Number of valid entries at the start of reporters.'] }),
        structFieldTypeNode({ name: 'reporters', type: arrayTypeNode(pk(), fixedCountNode(20)), docs: ['Reporter addresses.'] }),
        structFieldTypeNode({ name: 'owner', type: pk(), docs: ['Business owner.'] }),
        structFieldTypeNode({ name: 'adminCount', type: u8(), docs: ['Number of valid entries at the start of admins.'] }),
        structFieldTypeNode({ name: 'admins', type: arrayTypeNode(pk(), fixedCountNode(4)), docs: ['Admin addresses.'] }),
      ]),
    }),
    accountNode({
      name: 'feed',
      docs: ['Latest price of one feed.'],
      size: 90,
      pda: pdaLinkNode('feed'),
      discriminators: [fieldDiscriminatorNode('discriminator')],
      data: structTypeNode([
        discriminatorField(1),
        structFieldTypeNode({ name: 'feedId', type: feedIdType(), docs: ['Feed ID.'] }),
        structFieldTypeNode({ name: 'aggregatedTs', type: u48(), docs: ['Aggregation time, Unix seconds as u48 little-endian. 0 means never updated.'] }),
        structFieldTypeNode({ name: 'price', type: numberTypeNode('i128'), docs: ['Price, scaled by 10^decimals.'] }),
        structFieldTypeNode({ name: 'decimals', type: u8(), docs: ['Decimals of price.'] }),
        structFieldTypeNode({ name: 'onchainTs', type: u48(), docs: ['Clock `unix_timestamp` at the latest update, Unix seconds as u48 little-endian.'] }),
        structFieldTypeNode({ name: 'onchainSlot', type: numberTypeNode('u64'), docs: ['Slot of the latest update.'] }),
        structFieldTypeNode({ name: 'description', type: fixedSizeTypeNode(stringTypeNode('utf8'), 16), docs: ['Description, zero padded.'] }),
        structFieldTypeNode({ name: 'reserved', type: fixedSizeTypeNode(bytesTypeNode(), 32), docs: ['Reserved, always zero.'] }),
      ]),
    }),
  ],
  definedTypes: [
    definedTypeNode({
      name: 'priceUpdate',
      docs: ['One entry of an update_prices batch.'],
      type: structTypeNode([
        structFieldTypeNode({ name: 'feedId', type: feedIdType(), docs: ['Feed ID.'] }),
        structFieldTypeNode({ name: 'aggregatedTs', type: u48(), docs: ['Aggregation time, Unix seconds as u48 little-endian.'] }),
        structFieldTypeNode({ name: 'price', type: numberTypeNode('i128'), docs: ['Price, scaled by 10^decimals.'] }),
      ]),
    }),
  ],
  instructions: [
    instructionNode({
      name: 'updatePrices',
      docs: ['Writes a batch of prices. Signed by a Reporter. The i-th remaining account is the Feed of the i-th entry.'],
      discriminators: [fieldDiscriminatorNode('discriminator')],
      accounts: [
        instructionAccountNode({ name: 'reporter', isWritable: false, isSigner: true, docs: ['Reporter.'] }),
        configAccount(false),
        sysvar('clockSysvar', 'SysvarC1ock11111111111111111111111111111111', ['Clock sysvar.']),
      ],
      arguments: [
        discriminatorArg(0),
        instructionArgumentNode({ name: 'updates', type: arrayTypeNode(definedTypeLinkNode('priceUpdate'), prefixedCountNode(u8())), docs: ['Entries, at least one.'] }),
      ],
      remainingAccounts: [instructionRemainingAccountsNode(argumentValueNode('feeds'), { isWritable: true, docs: ['Feed PDAs, one per entry in order.'] })],
    }),
    instructionNode({
      name: 'initialize',
      docs: ['Creates the Config with the upgrade authority as the Owner.'],
      discriminators: [fieldDiscriminatorNode('discriminator')],
      accounts: [
        instructionAccountNode({ name: 'authority', isWritable: true, isSigner: true, docs: ['Upgrade authority, pays the Config rent.'] }),
        configAccount(true),
        instructionAccountNode({ name: 'program', isWritable: false, isSigner: false, docs: ['This program.'], defaultValue: programIdValueNode() }),
        instructionAccountNode({ name: 'programData', isWritable: false, isSigner: false, docs: ['ProgramData account of this program.'] }),
        systemProgram(),
      ],
      arguments: [discriminatorArg(1)],
    }),
    setRole('setAdmin', 2, 'Admin'),
    setRole('setReporter', 3, 'Reporter'),
    instructionNode({
      name: 'transferOwner',
      docs: ['Hands the Owner role to a new address at once. Signed by the Owner.'],
      discriminators: [fieldDiscriminatorNode('discriminator')],
      accounts: [
        instructionAccountNode({ name: 'owner', isWritable: false, isSigner: true, docs: ['Owner.'] }),
        configAccount(true),
      ],
      arguments: [
        discriminatorArg(4),
        instructionArgumentNode({ name: 'newOwner', type: pk(), docs: ['New Owner, which does not sign.'] }),
      ],
    }),
    instructionNode({
      name: 'createFeed',
      docs: ['Creates the Feed PDA of a feed ID. Signed by an Admin, which pays the rent.'],
      discriminators: [fieldDiscriminatorNode('discriminator')],
      accounts: [
        instructionAccountNode({ name: 'admin', isWritable: true, isSigner: true, docs: ['Admin, pays the Feed rent.'] }),
        configAccount(false),
        instructionAccountNode({ name: 'feed', isWritable: true, isSigner: false, docs: ['Feed PDA.'], defaultValue: pdaValueNode(pdaLinkNode('feed'), [pdaSeedValueNode('feedId', argumentValueNode('feedId'))]) }),
        systemProgram(),
      ],
      arguments: [
        discriminatorArg(5),
        instructionArgumentNode({ name: 'feedId', type: feedIdType(), docs: ['Feed ID.'] }),
        instructionArgumentNode({ name: 'decimals', type: u8(), docs: ['Decimals of the price.'] }),
        instructionArgumentNode({ name: 'description', type: sizePrefixTypeNode(stringTypeNode('utf8'), u8()), docs: ['Description, at most 16 bytes.'] }),
      ],
    }),
    instructionNode({
      name: 'closeFeed',
      docs: ['Permanently closes a Feed, keeping a 1-byte record and refunding the rest. Signed by the Owner.'],
      discriminators: [fieldDiscriminatorNode('discriminator')],
      accounts: [
        instructionAccountNode({ name: 'owner', isWritable: false, isSigner: true, docs: ['Owner.'] }),
        configAccount(false),
        sysvar('rentSysvar', 'SysvarRent111111111111111111111111111111111', ['Rent sysvar.']),
        instructionAccountNode({ name: 'feed', isWritable: true, isSigner: false, docs: ['Feed PDA.'], defaultValue: pdaValueNode(pdaLinkNode('feed'), [pdaSeedValueNode('feedId', argumentValueNode('feedId'))]) }),
        instructionAccountNode({ name: 'recipient', isWritable: true, isSigner: false, docs: ['Receives the refund, an existing rent-exempt account not owned by this program.'] }),
      ],
      arguments: [
        discriminatorArg(6),
        instructionArgumentNode({ name: 'feedId', type: feedIdType(), docs: ['Feed ID.'] }),
      ],
    }),
  ],
  errors,
});

const json = JSON.stringify(JSON.parse(createFromRoot(rootNode(program)).getJson()), null, 2);
writeFileSync(new URL('./atlas_push_oracle.json', import.meta.url), `${json}\n`);

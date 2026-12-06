# Macksie Creator Media and Adult Publishing

**State:** Product direction and release gates; adult publishing and payment
features are not live.

## The opening

Macksie can compete by giving creators a durable address, portable audience,
direct relationships, clear prices, and control of their files and customer
data. The goal is to make the creator's own space feel like the primary
product, with Macksie supplying software and protocol rather than owning the
creator's identity or audience. Adult publishing can be a first-class lawful
use of that system. Privacy should reduce unnecessary collection and exposure,
not conceal abuse or promise immunity.

The differentiator should be practical: creator-owned pages and archives,
exportable subscribers and posts where consent and privacy allow, pay-what-you-
want and tips, direct creator-controlled Lightning receipts, private encrypted
messages where technically verified, and transparent community rules. Do not
make sensational claims about competitors or promise that creators can never
be deplatformed; payment partners, networks, hosts, and local laws still set
their own requirements.

## Language and mature-content controls

- Every public post can carry an author-selected language label and an adult
  content warning. Labels are signed with the post. An absent or untrusted
  label must be treated as unknown, not proof that content is safe.
- Adult content is hidden behind a clear warning by default in personal feed
  views. Each person can change that choice and can limit a feed to selected
  language labels. Filters change only that viewer's experience; they do not
  delete, report, or downrank a source post for everyone.
- Language labels are creator-supplied in v1. Do not silently run language or
  sexual-content classification over private messages or Vault files. An
  optional on-device model may later suggest labels for public drafts, with
  the author's explicit review before publishing.
- A post label is not age assurance. Age controls must be designed for the
  jurisdictions served and must not reveal a user's legal identity to the
  audience. Macksie must not claim an adult area is age-verified until the
  verification and enforcement path is implemented and reviewed.

## Adult publishing safety gate

Before a node or hosted Macksie service enables public adult publishing or
adult creator payments, it needs a reviewed operating plan that covers:

1. Creator age and identity checks appropriate to the applicable law, with
   the least identity data retained and a clear appeal/correction path.
2. A reliable way to verify documented consent and age for every depicted
   person and to keep required records under appropriate access controls.
3. Strict prohibitions and urgent response for child sexual abuse material,
   non-consensual intimate imagery, sexual deepfakes, trafficking,
   coercion, doxxing, and threats. Reports need specialist escalation,
   evidence minimization, user notice where permitted, and a documented
   appeal route for other actions.
4. Buyer age-screening where required, transparent renewals and cancellation,
   refunds and chargebacks, seller tax reporting, and a support contact.
5. A public-content community moderation process plus a separate formal
   rights/legal-notice workflow. User reports are signals, not findings;
   community votes never replace required legal process.
6. A processor and acquiring bank that have expressly underwritten the exact
   adult user-generated-content, subscriptions, tips, and messaging model in
   writing. Terms must be checked before each launch. Stripe currently lists
   pornography and sexually explicit material as prohibited, so ordinary
   Stripe Connect plans in the generic value-exchange roadmap do not enable
   this adult business model.

Until these gates are met, adult labels and viewer filters are local product
primitives. There is no adult-content storefront, public hosted adult media,
or adult card checkout.

## Payments

Lightning can be offered as a creator-controlled rail when a creator connects
a supported wallet or Lightning Address and the buyer confirms amount and
recipient. The creator receives payment directly; Macksie does not hold a
wallet balance, custody keys, create escrow, or silently spend. A Lightning
payment is not a way around age, sanctions, tax, consumer-protection, or other
applicable rules. For split payments, show every recipient and percentage
before the buyer approves. Keep an invoice/receipt status record without
storing wallet secrets.

Card payments are a separate product decision. Use only a provider that
explicitly accepts the platform and adult content category, supports creator
onboarding and payouts in the selected regions, and provides workable
refunds, chargebacks, and reporting. Do not route adult checkout through an
ordinary general-purpose merchant account or disguise the transaction.

## Privacy boundaries

Private files and one-to-one conversations are not public feeds and are not
community moderation targets by default. Use end-to-end encryption for
conversations and private shares when implemented. A user may explicitly
submit a specific item to a report or support process; explain what leaves
their private space and to whom. Preserve only necessary security and
transaction records under a published retention policy. Private-by-default
does not mean invulnerable to device access, recipient copying, valid legal
process, or an operator's technical limits.

## Operating model and legal framing

Users create and are responsible for the content they submit and the rights
they claim. Macksie separately owns its service choices, editorial material,
moderation operations, and legal obligations. U.S. Section 230 may be relevant
to third-party content and good-faith moderation, but it is not blanket
immunity and has statutory exceptions. Copyright receives its own Section 512
notice/counter-notice path where applicable. Obtain qualified counsel before
launching hosted adult publishing, payment, or user-generated public media.

Sources to re-check at implementation and launch:

- [47 U.S.C. § 230](https://uscode.house.gov/view.xhtml?req=%28title%3A47+section%3A230+edition%3Aprelim%29)
- [U.S. Copyright Office, Section 512](https://copyright.gov/512/)
- [Stripe prohibited and restricted businesses](https://stripe.com/legal/restricted-businesses)
- [Stripe restricted-business FAQ](https://support.stripe.com/questions/prohibited-and-restricted-business-list-faqs)
- [Podcasting 2.0 value recipients](https://podcasting2.org/docs/podcast-namespace/tags/value-recipient)

## First implementation already in progress

Plaza post protocol v2 adds signed author-selected language and an adult
content label while retaining v1 signature verification. Plaza displays an
adult warning before revealing a labeled post. Sanctuary lets each Core
restrict its personal feed to selected language tags and hides labeled adult
posts by default. These labels do not verify age, rights, consent, or legal
compliance; public adult distribution remains gated as above.

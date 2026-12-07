'use strict';
/* THE KNIGHT'S LIBRARY — a founding shelf of free redistributable
   works, shelved under the knight's name (founder's direction
   2026-11-28 ~20:10: "we had some ideas about adding free
   redistributable media from the internet and we could do that on
   the knight account" + "I want Macksie to be a place to learn").

   The hard lesson of 2026-10-22 governs every row: never invent
   content in his name. Each work below is REAL, and its license was
   read off its own source page on the `checked` date — the evidence
   sentence rides in `licenseNote`, verbatim in substance from the
   source. Nothing is hosted here and nothing is hotlinked: the room
   links to the work's own page at its source, where it can be read,
   heard, or watched. A work joins this shelf only with a license
   field AND a source URL — the library tests refuse a row without
   both.

   Licenses admitted: public domain, CC0, CC-BY (attribution carried
   on the card). This shelf happens to need no CC-BY rows: every work
   here is public domain or CC0.

   GROWN 2026-12-01 at the founder's word ("add more free books and
   music and videos"): 69 further works, each verified the same way —
   the license read off the work's own source page on the `checked`
   date, the evidence sentence riding in `licenseNote`. Titles whose
   status was murky were skipped, not shelved (among them Metropolis,
   Plan 9 from Outer Space, and The Gold Rush — contested or
   self-contradictory pages). Works from before the written record
   (Homer, Marcus Aurelius) were also left off: the shelf's year
   field must be honest, and no honest year exists for them. */

const SHELF = [
  /* ---------------- books / texts — Project Gutenberg ----------------
     Each eBook page carries the field "Copyright: Public domain in
     the USA." — read on the page for every title below. */
  {
    id: 'alice-in-wonderland', kind: 'book',
    title: "Alice's Adventures in Wonderland", author: 'Lewis Carroll', year: 1865,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/11', sourceName: 'Project Gutenberg',
    checked: '2026-11-28',
  },
  {
    id: 'sherlock-holmes', kind: 'book',
    title: 'The Adventures of Sherlock Holmes', author: 'Arthur Conan Doyle', year: 1892,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/1661', sourceName: 'Project Gutenberg',
    checked: '2026-11-28',
  },
  {
    id: 'pride-and-prejudice', kind: 'book',
    title: 'Pride and Prejudice', author: 'Jane Austen', year: 1813,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/1342', sourceName: 'Project Gutenberg',
    checked: '2026-11-28',
  },
  {
    id: 'frankenstein', kind: 'book',
    title: 'Frankenstein; Or, The Modern Prometheus', author: 'Mary Wollstonecraft Shelley', year: 1818,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/84', sourceName: 'Project Gutenberg',
    checked: '2026-11-28',
  },
  {
    id: 'frederick-douglass', kind: 'book',
    title: 'Narrative of the Life of Frederick Douglass, an American Slave', author: 'Frederick Douglass', year: 1845,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/23', sourceName: 'Project Gutenberg',
    checked: '2026-11-28',
  },
  {
    id: 'origin-of-species', kind: 'book',
    title: 'On the Origin of Species', author: 'Charles Darwin', year: 1859,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA." (the 1859 first edition)',
    source: 'https://www.gutenberg.org/ebooks/1228', sourceName: 'Project Gutenberg',
    checked: '2026-11-28',
  },

  /* -------- books, second shelving (2026-12-01) — Project Gutenberg --------
     Same law as the founding shelf: each page's Copyright field read
     "Public domain in the USA." on the checked date. */
  {
    id: 'moby-dick', kind: 'book',
    title: 'Moby Dick; Or, The Whale', author: 'Herman Melville', year: 1851,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/2701', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'a-tale-of-two-cities', kind: 'book',
    title: 'A Tale of Two Cities', author: 'Charles Dickens', year: 1859,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/98', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'great-expectations', kind: 'book',
    title: 'Great Expectations', author: 'Charles Dickens', year: 1861,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/1400', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'jane-eyre', kind: 'book',
    title: 'Jane Eyre: An Autobiography', author: 'Charlotte Brontë', year: 1847,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/1260', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'wuthering-heights', kind: 'book',
    title: 'Wuthering Heights', author: 'Emily Brontë', year: 1847,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/768', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-scarlet-letter', kind: 'book',
    title: 'The Scarlet Letter', author: 'Nathaniel Hawthorne', year: 1850,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/33', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'adventures-of-huckleberry-finn', kind: 'book',
    title: 'Adventures of Huckleberry Finn', author: 'Mark Twain', year: 1884,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/76', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'little-women', kind: 'book',
    title: 'Little Women', author: 'Louisa May Alcott', year: 1868,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/514', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'treasure-island', kind: 'book',
    title: 'Treasure Island', author: 'Robert Louis Stevenson', year: 1883,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/120', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'dr-jekyll-and-mr-hyde', kind: 'book',
    title: 'The Strange Case of Dr Jekyll and Mr Hyde', author: 'Robert Louis Stevenson', year: 1886,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/43', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'dracula', kind: 'book',
    title: 'Dracula', author: 'Bram Stoker', year: 1897,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/345', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-picture-of-dorian-gray', kind: 'book',
    title: 'The Picture of Dorian Gray', author: 'Oscar Wilde', year: 1890,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/174', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-time-machine', kind: 'book',
    title: 'The Time Machine', author: 'H. G. Wells', year: 1895,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/35', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-war-of-the-worlds', kind: 'book',
    title: 'The War of the Worlds', author: 'H. G. Wells', year: 1898,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/36', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-invisible-man', kind: 'book',
    title: 'The Invisible Man: A Grotesque Romance', author: 'H. G. Wells', year: 1897,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/5230', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'twenty-thousand-leagues-under-the-sea', kind: 'book',
    title: 'Twenty Thousand Leagues under the Sea', author: 'Jules Verne', year: 1870,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/164', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'around-the-world-in-eighty-days', kind: 'book',
    title: 'Around the World in Eighty Days', author: 'Jules Verne', year: 1872,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/103', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-count-of-monte-cristo', kind: 'book',
    title: 'The Count of Monte Cristo', author: 'Alexandre Dumas', year: 1844,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/1184', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'les-miserables', kind: 'book',
    title: 'Les Misérables', author: 'Victor Hugo', year: 1862,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA." English translation by Isabel Florence Hapgood.',
    source: 'https://www.gutenberg.org/ebooks/135', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'crime-and-punishment', kind: 'book',
    title: 'Crime and Punishment', author: 'Fyodor Dostoyevsky', year: 1866,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA." English translation by Constance Garnett.',
    source: 'https://www.gutenberg.org/ebooks/2554', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'heart-of-darkness', kind: 'book',
    title: 'Heart of Darkness', author: 'Joseph Conrad', year: 1899,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/219', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-call-of-the-wild', kind: 'book',
    title: 'The Call of the Wild', author: 'Jack London', year: 1903,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/215', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-prince', kind: 'book',
    title: 'The Prince', author: 'Niccolò Machiavelli', year: 1532,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA." English translation by W. K. Marriott.',
    source: 'https://www.gutenberg.org/ebooks/1232', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'walden', kind: 'book',
    title: 'Walden', author: 'Henry David Thoreau', year: 1854,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/205', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'leaves-of-grass', kind: 'book',
    title: 'Leaves of Grass', author: 'Walt Whitman', year: 1855,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/1322', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'poems-by-emily-dickinson', kind: 'book',
    title: 'Poems by Emily Dickinson, Three Series, Complete', author: 'Emily Dickinson', year: 1890,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/12242', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-wonderful-wizard-of-oz', kind: 'book',
    title: 'The Wonderful Wizard of Oz', author: 'L. Frank Baum', year: 1900,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/55', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'peter-pan', kind: 'book',
    title: 'Peter Pan', author: 'J. M. Barrie', year: 1911,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/16', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-secret-garden', kind: 'book',
    title: 'The Secret Garden', author: 'Frances Hodgson Burnett', year: 1911,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/113', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'anne-of-green-gables', kind: 'book',
    title: 'Anne of Green Gables', author: 'L. M. Montgomery', year: 1908,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/45', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'grimms-fairy-tales', kind: 'book',
    title: "Grimms' Fairy Tales", author: 'Jacob Grimm and Wilhelm Grimm', year: 1812,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/2591', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },
  {
    id: 'the-jungle-book', kind: 'book',
    title: 'The Jungle Book', author: 'Rudyard Kipling', year: 1894,
    license: 'Public domain',
    licenseNote: 'Project Gutenberg marks this eBook "Public domain in the USA."',
    source: 'https://www.gutenberg.org/ebooks/236', sourceName: 'Project Gutenberg',
    checked: '2026-12-01',
  },

  /* ---------------- audio — LibriVox + Wikimedia Commons ----------------
     LibriVox's own public-domain page states: "all our recordings are
     public domain... anyone can use all our recordings however they
     wish" — read at librivox.org/pages/public-domain/. */
  {
    id: 'alice-audio', kind: 'audio',
    title: "Alice's Adventures in Wonderland (audiobook)", author: 'Lewis Carroll — read by LibriVox volunteers', year: 1865,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish."',
    source: 'https://librivox.org/alices-adventures-in-wonderland-by-lewis-carroll/', sourceName: 'LibriVox',
    checked: '2026-11-28',
  },
  {
    id: 'sherlock-holmes-audio', kind: 'audio',
    title: 'The Adventures of Sherlock Holmes (audiobook)', author: 'Arthur Conan Doyle — read by Ruth Golding', year: 1892,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish."',
    source: 'https://librivox.org/the-adventures-of-sherlock-holmes-by-sir-arthur-conan-doyle/', sourceName: 'LibriVox',
    checked: '2026-11-28',
  },
  {
    id: 'pride-and-prejudice-audio', kind: 'audio',
    title: 'Pride and Prejudice (audiobook)', author: 'Jane Austen — read by LibriVox volunteers', year: 1813,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish."',
    source: 'https://librivox.org/pride-and-prejudice-by-jane-austen/', sourceName: 'LibriVox',
    checked: '2026-11-28',
  },
  {
    id: 'art-of-war-audio', kind: 'audio',
    title: 'The Art of War (audiobook)', author: 'Sun Tzu — translated by Lionel Giles, read by LibriVox volunteers', year: 1910,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." (the Giles translation, 1910)',
    source: 'https://librivox.org/the-art-of-war-by-sun-tzu/', sourceName: 'LibriVox',
    checked: '2026-11-28',
  },
  {
    id: 'beethoven-ninth-scherzo', kind: 'audio',
    title: 'Symphony No. 9 — II. Molto vivace', author: 'Ludwig van Beethoven — a CC0 rendering by Drummyfish', year: 1824,
    license: 'CC0 1.0',
    licenseNote: 'Wikimedia Commons: this file "is made available under the Creative Commons CC0 1.0 Universal Public Domain Dedication." The composition is Beethoven\'s; the recording is a rendering of the score, given away under CC0.',
    source: 'https://commons.wikimedia.org/wiki/File:Sym_9_Second_Movement.ogg', sourceName: 'Wikimedia Commons',
    checked: '2026-11-28',
  },

  /* -------- audio, second shelving (2026-12-01) — music first --------
     For music the RECORDING's license governs, not the composition's:
     every file page below carries its own public-domain release or
     CC0 dedication for the recording itself, read on the page. */
  {
    id: 'chopin-ballade-1', kind: 'audio',
    title: 'Ballade No. 1 in G minor, Op. 23', author: 'Frédéric Chopin — performed by Donald Betts (Musopen)', year: 1835,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons file page, Recording: "This work has been released into the public domain by its author, Musopen. This applies worldwide."',
    source: 'https://commons.wikimedia.org/wiki/File:Frederic_Chopin_-_ballade_no._1_in_g_minor,_op._23.ogg', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'chopin-nocturne-op55-1', kind: 'audio',
    title: 'Nocturne in F minor, Op. 55 No. 1', author: 'Frédéric Chopin — performed by Luke Faulkner', year: 1844,
    license: 'CC0 1.0',
    licenseNote: 'Wikimedia Commons file page: "This file is made available under the Creative Commons CC0 1.0 Universal Public Domain Dedication."',
    source: 'https://commons.wikimedia.org/wiki/File:Chopin_-_Nocturne-op-55-no-1.ogg', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'bach-well-tempered-clavier-1', kind: 'audio',
    title: 'Prelude and Fugue No. 1 in C major, BWV 846 (Well-Tempered Clavier)', author: 'Johann Sebastian Bach — Musopen recording', year: 1722,
    license: 'CC0 1.0',
    licenseNote: 'Wikimedia Commons file page: "This file is made available under the Creative Commons CC0 1.0 Universal Public Domain Dedication." Described as "Public domain music from musopen.com".',
    source: 'https://commons.wikimedia.org/wiki/File:JS_Bach_-_Well_Tempered_Clavier_-_Prelude_in_Fugue_No.1_in_C_major.ogg', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'bach-goldberg-aria', kind: 'audio',
    title: 'Goldberg Variations — Aria', author: 'Johann Sebastian Bach — performed by Shelley Katz (Musopen)', year: 1741,
    license: 'CC0 1.0',
    licenseNote: 'Wikimedia Commons file page: "This file is made available under the Creative Commons CC0 1.0 Universal Public Domain Dedication."',
    source: 'https://commons.wikimedia.org/wiki/File:Bach,_Goldberg_Variations,_Aria_(Musopen_version).ogg', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'bach-italian-concerto-1', kind: 'audio',
    title: 'Italian Concerto, BWV 971 — 1st movement', author: 'Johann Sebastian Bach — performed by Radek Materka', year: 1735,
    license: 'CC0 1.0',
    licenseNote: 'Wikimedia Commons file page: "This file is made available under the Creative Commons CC0 1.0 Universal Public Domain Dedication." File page Date: 1735, source Musopen.',
    source: 'https://commons.wikimedia.org/wiki/File:J._S._Bach_-_Italian_Concerto,_BWV._971_-_1._Without_tempo_indication.ogg', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'mozart-sonata-16-k545', kind: 'audio',
    title: "Piano Sonata No. 16 in C major, K. 545 'Sonata facile' — I. Allegro", author: 'Wolfgang Amadeus Mozart — performed by Robin Alciatore (Musopen)', year: 1788,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons file page, Recording: "This work has been released into the public domain by its author, Musopen. This applies worldwide."',
    source: "https://commons.wikimedia.org/wiki/File:Wolfgang_Amadeus_Mozart_-_sonata_no._16_in_c_major,_k.545_'sonata_facile'_-_i._allegro.ogg", sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'mozart-symphony-40-1', kind: 'audio',
    title: 'Symphony No. 40 in G minor, K. 550 — I. Molto allegro', author: 'Wolfgang Amadeus Mozart — Musopen Symphony', year: 1788,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons file page, Recording: "This work has been released into the public domain by its author, Musopen. This applies worldwide."',
    source: 'https://commons.wikimedia.org/wiki/File:Mozart_-_Symphony_No._40_in_G_minor,_K550_-_I._Molto_allegro_(Musopen_Symphony).flac', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'beethoven-moonlight-1', kind: 'audio',
    title: "Piano Sonata No. 14 'Moonlight', Op. 27 No. 2 — I. Adagio sostenuto", author: 'Ludwig van Beethoven — performed by Paul Pitman for Musopen', year: 1801,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons file page, Recording: "This work has been released into the public domain by its author, musopen.com. This applies worldwide."',
    source: "https://commons.wikimedia.org/wiki/File:Ludwig_van_Beethoven_-_sonata_no._14_in_c_sharp_minor_'moonlight',_op._27_no._2_-_i._adagio_sostenuto.ogg", sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'beethoven-pathetique-3', kind: 'audio',
    title: "Piano Sonata No. 8 'Pathétique', Op. 13 — III. Rondo: Allegro", author: 'Ludwig van Beethoven — performed by Paul Pitman', year: 1799,
    license: 'CC0 1.0',
    licenseNote: 'Wikimedia Commons file page: "This file is made available under the Creative Commons CC0 1.0 Universal Public Domain Dedication."',
    source: 'https://commons.wikimedia.org/wiki/File:Beethoven,_Sonata_No._8_in_C_Minor_Pathetique,_Op._13_-_III._Rondo_-_Allegro.ogg', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'schubert-wanderer-fantasy-1', kind: 'audio',
    title: "Wanderer Fantasy in C major, Op. 15 (D. 760) — I. Allegro con fuoco", author: 'Franz Schubert — performed by Daniel Blanch (Musopen)', year: 1822,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons file page: "This work has been released into the public domain by its author, Musopen. This applies worldwide." File page Date: 1822.',
    source: "https://commons.wikimedia.org/wiki/File:Franz_Schubert_-_fantasy_in_c_major_op.15_d.760_'wanderer'_-_i._allegro_con_fuoco.ogg", sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'debussy-childrens-corner', kind: 'audio',
    title: "Children's Corner, L. 113", author: 'Claude Debussy — rendering by Pracchia-78', year: 1908,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons file page: "I, the copyright holder of this work, release this work into the public domain. This applies worldwide." It is a virtual-piano (synthesizer) rendering of the score, not a live performance.',
    source: "https://commons.wikimedia.org/wiki/File:Claude_Debussy_-_Children%27s_Corner.ogg", sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },

  /* -------- audio, second shelving (2026-12-01) — audiobooks -------- */
  {
    id: 'moby-dick-audio', kind: 'audio',
    title: 'Moby Dick (audiobook)', author: 'Herman Melville — read by Stewart Wills', year: 1851,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." Catalogue page lists Stewart Wills as reader of all 44 sections.',
    source: 'https://librivox.org/moby-dick-by-herman-melville/', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'jane-eyre-audio', kind: 'audio',
    title: 'Jane Eyre (audiobook)', author: 'Charlotte Brontë — read by LibriVox volunteers', year: 1847,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." Catalogue page is a group recording with many volunteer readers.',
    source: 'https://librivox.org/jane-eyre-by-charlotte-bront/', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'dracula-audio', kind: 'audio',
    title: 'Dracula (audiobook)', author: 'Bram Stoker — read by LibriVox volunteers', year: 1897,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." Catalogue page is a group recording (27 chapters, many readers).',
    source: 'https://librivox.org/dracula-by-bram-stoker/', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'time-machine-audio', kind: 'audio',
    title: 'The Time Machine (audiobook)', author: 'H. G. Wells — read by LibriVox volunteers', year: 1895,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." Catalogue page: "first published in 1895"; group recording.',
    source: 'https://librivox.org/the-time-machine-by-hg-wells/', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'tale-of-two-cities-audio', kind: 'audio',
    title: 'A Tale of Two Cities (audiobook)', author: 'Charles Dickens — read by Paul Adams', year: 1859,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." This is the version 2 catalogue page; Paul Adams reads all 45 sections.',
    source: 'https://librivox.org/4934', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'tom-sawyer-audio', kind: 'audio',
    title: 'The Adventures of Tom Sawyer (audiobook)', author: 'Mark Twain — read by John Greenman', year: 1876,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." Catalogue page dates the book to 1876; the linked Archive item credits John Greenman as reader.',
    source: 'https://librivox.org/448', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'count-of-monte-cristo-audio', kind: 'audio',
    title: 'The Count of Monte Cristo (audiobook)', author: 'Alexandre Dumas — read by LibriVox volunteers', year: 1844,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." Catalogue page: "The writing of the work was completed in 1844." This recording contains alternate versions of some chapters.',
    source: 'https://librivox.org/the-count-of-monte-cristo-by-alexandre-dumas/', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'crime-and-punishment-audio', kind: 'audio',
    title: 'Crime and Punishment (audiobook)', author: 'Fyodor Dostoyevsky — read by Mark Nelson', year: 1866,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." This is the version 3 catalogue page; Mark Nelson reads all 41 sections.',
    source: 'https://librivox.org/crime-and-punishment-version-3-by-fyodor-dostoyevsky/', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },
  {
    id: 'walden-audio', kind: 'audio',
    title: 'Walden (audiobook)', author: 'Henry David Thoreau — read by Gord Mackenzie', year: 1854,
    license: 'Public domain',
    licenseNote: 'LibriVox: "all our recordings are public domain — anyone can use all our recordings however they wish." Catalogue page: "Published in 1854"; the linked Archive item credits Gord Mackenzie as reader.',
    source: 'https://librivox.org/walden-by-henry-david-thoreau/', sourceName: 'LibriVox',
    checked: '2026-12-01',
  },

  /* ---------------- film / video — Internet Archive, Commons, NASA ----------------
     The Archive item pages below carry "Usage: Public Domain Mark 1.0"
     in their own metadata — read on each page. */
  {
    id: 'trip-to-the-moon', kind: 'film',
    title: 'A Trip to the Moon (Le Voyage dans la Lune)', author: 'Georges Méliès', year: 1902,
    license: 'Public domain',
    licenseNote: 'The Internet Archive marks this item "Public Domain Mark 1.0." The 1902 film itself; the later hand-colored restoration is a separate work and is not this copy.',
    source: 'https://archive.org/details/a-trip-to-the-moon-le-voyage-dans-la-lune-1902', sourceName: 'Internet Archive',
    checked: '2026-11-28',
  },
  {
    id: 'the-general', kind: 'film',
    title: 'The General', author: 'Buster Keaton & Clyde Bruckman', year: 1926,
    license: 'Public domain',
    licenseNote: 'The Internet Archive marks this item "Public Domain Mark 1.0" — the film entered the U.S. public domain when its copyright was not renewed.',
    source: 'https://archive.org/details/the-general-1926_202505', sourceName: 'Internet Archive',
    checked: '2026-11-28',
  },
  {
    id: 'caligari', kind: 'film',
    title: 'The Cabinet of Dr. Caligari', author: 'Robert Wiene', year: 1920,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons: "This image is in the public domain in the United States" (first published before 1931).',
    source: 'https://commons.wikimedia.org/wiki/File:The_Cabinet_of_Dr._Caligari.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-11-28',
  },
  {
    id: 'night-of-the-living-dead', kind: 'film',
    title: 'Night of the Living Dead', author: 'George A. Romero', year: 1968,
    license: 'Public domain',
    licenseNote: 'The Internet Archive marks this item "Public Domain Mark 1.0" — the film was released without a copyright notice and entered the public domain on release.',
    source: 'https://archive.org/details/night-of-the-living-dead_1968', sourceName: 'Internet Archive',
    checked: '2026-11-28',
  },
  {
    id: 'apollo-11', kind: 'film',
    title: 'Apollo 11 — the first lunar landing (video library)', author: 'NASA', year: 1969,
    license: 'Public domain',
    licenseNote: 'NASA, on its Apollo 11 Video Library page: "The video clips are in the public domain."',
    source: 'https://www.nasa.gov/wp-content/uploads/static/history//alsj/a11/video11.html', sourceName: 'NASA',
    checked: '2026-11-28',
  },

  /* -------- film, second shelving (2026-12-01) — Commons + Archive --------
     Each file/item page below states the public-domain basis on the
     page itself; the sentence rides in licenseNote. */
  {
    id: 'nosferatu', kind: 'film',
    title: 'Nosferatu', author: 'F. W. Murnau', year: 1922,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this 1947 English-titles version of the 1922 film is in the public domain in the United States because it was published in the United States between 1931 and 1977, inclusive, without a copyright notice.',
    source: 'https://commons.wikimedia.org/wiki/File:Nosferatu_(1922,_English_titles_1947).webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'battleship-potemkin', kind: 'film',
    title: 'Battleship Potemkin', author: 'Sergei Eisenstein', year: 1925,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this work is in the public domain in the United States because it was published (or registered with the U.S. Copyright Office) before January 1, 1931, and is also public domain in Russia as a film first shown before January 1, 1931.',
    source: 'https://commons.wikimedia.org/wiki/File:Battleship_Potemkin_(1925)_with_English_subtitles.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'man-with-a-movie-camera', kind: 'film',
    title: 'Man with a Movie Camera', author: 'Dziga Vertov', year: 1929,
    license: 'Public domain',
    licenseNote: 'The Wikimedia Commons file description states the film is "Public domain in Russia and in USA"; the Commons copy was trimmed to remove copyrightable elements from the BFI restoration, leaving the 1929 film itself.',
    source: 'https://commons.wikimedia.org/wiki/File:Man_with_a_Movie_Camera_(1929)_by_Dziga_Vertov.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'the-kid', kind: 'film',
    title: 'The Kid', author: 'Charlie Chaplin', year: 1921,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons marks this file with the Public domain icon and lists the United States as public domain; the film is Chaplin\'s original 1921 cut, published before January 1, 1931.',
    source: 'https://commons.wikimedia.org/wiki/File:The_Kid_(1921).webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'steamboat-bill-jr', kind: 'film',
    title: 'Steamboat Bill Jr.', author: 'Charles Riesner', year: 1928,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons marks this file with the Public domain icon; the film\'s copyright was not renewed and expired in 1956, so the film is in the public domain.',
    source: 'https://commons.wikimedia.org/wiki/File:Steamboat_Bill_Jr._(1928)_by_Charles_Riesner.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'phantom-of-the-opera', kind: 'film',
    title: 'The Phantom of the Opera', author: 'Rupert Julian', year: 1925,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this work is in the public domain in the United States because it was published (or registered with the U.S. Copyright Office) before January 1, 1931.',
    source: 'https://commons.wikimedia.org/wiki/File:The_Phantom_of_the_Opera_(1925).webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'the-great-train-robbery', kind: 'film',
    title: 'The Great Train Robbery', author: 'Edwin S. Porter', year: 1903,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons hosts this Library of Congress copy as a public domain work; the film was published in the United States in 1903, long before the January 1, 1931 public-domain cutoff.',
    source: 'https://commons.wikimedia.org/wiki/File:The_Great_Train_Robbery_1903.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'thief-of-bagdad', kind: 'film',
    title: 'The Thief of Bagdad', author: 'Raoul Walsh', year: 1924,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons hosts the full film as a public domain work (permission: PD-US); it was published in the United States in 1924, before January 1, 1931.',
    source: 'https://commons.wikimedia.org/wiki/File:The_Thief_of_Bagdad_(1924).webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'the-lost-world', kind: 'film',
    title: 'The Lost World', author: 'Harry O. Hoyt', year: 1925,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons hosts this film, sourced from the Internet Archive, under a public domain licence; it was published in the United States in 1925, before January 1, 1931.',
    source: 'https://commons.wikimedia.org/wiki/File:The_Lost_World_(1925)_(640x480).webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'white-zombie', kind: 'film',
    title: 'White Zombie', author: 'Victor Halperin', year: 1932,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this work is in the public domain because it was published in the United States between 1931 and 1963, and although there may or may not have been a copyright notice, the copyright was not renewed.',
    source: 'https://commons.wikimedia.org/wiki/File:White_Zombie_(1932)_by_Victor_Hugo_Halperin_HR.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'gullivers-travels', kind: 'film',
    title: "Gulliver's Travels", author: 'Dave Fleischer', year: 1939,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this work is in the public domain because it was published in the United States between 1931 and 1963, and although there may or may not have been a copyright notice, the copyright was not renewed.',
    source: 'https://commons.wikimedia.org/wiki/File:Gulliver%27s_Travels_(1939).webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'his-girl-friday', kind: 'film',
    title: 'His Girl Friday', author: 'Howard Hawks', year: 1940,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this work is in the public domain because it was published in the United States between 1931 and 1963, and although there may or may not have been a copyright notice, the copyright was not renewed.',
    source: 'https://commons.wikimedia.org/wiki/File:His_Girl_Friday.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'charade', kind: 'film',
    title: 'Charade', author: 'Stanley Donen', year: 1963,
    license: 'Public domain',
    licenseNote: 'The Internet Archive marks this item "Public Domain Mark 1.0" — the film entered the public domain immediately upon its 1963 release because the opening credits omitted the required copyright notice (the word "copyright" or © symbol).',
    source: 'https://archive.org/details/charade_202604', sourceName: 'Internet Archive',
    checked: '2026-12-01',
  },
  {
    id: 'dementia-13', kind: 'film',
    title: 'Dementia 13', author: 'Francis Ford Coppola', year: 1963,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this work is in the public domain because it was published in the United States between 1931 and 1963, and although there may or may not have been a copyright notice, the copyright was not renewed.',
    source: 'https://commons.wikimedia.org/wiki/File:Dementia_13_(1963)_by_Francis_Ford_Coppola_3.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'carnival-of-souls', kind: 'film',
    title: 'Carnival of Souls', author: 'Herk Harvey', year: 1962,
    license: 'Public domain',
    licenseNote: 'The Internet Archive item carries Public Domain Mark 1.0 — the film is in the public domain in the United States because its original release prints carried no valid copyright notice.',
    source: 'https://archive.org/details/CarnivalOfSoulsVideoQualityUpgrade', sourceName: 'Internet Archive',
    checked: '2026-12-01',
  },
  {
    id: 'little-shop-of-horrors', kind: 'film',
    title: 'The Little Shop of Horrors', author: 'Roger Corman', year: 1960,
    license: 'Public domain',
    licenseNote: 'Wikimedia Commons states this work is in the public domain in the United States because it was published in the United States between 1931 and 1977, inclusive, without a copyright notice.',
    source: 'https://commons.wikimedia.org/wiki/File:The_Little_Shop_of_Horrors_(1960)_by_Roger_Corman.webm', sourceName: 'Wikimedia Commons',
    checked: '2026-12-01',
  },
  {
    id: 'duck-and-cover', kind: 'film',
    title: 'Duck and Cover', author: 'Anthony Rizzo', year: 1951,
    license: 'Public domain',
    licenseNote: 'This Prelinger Archives item on the Internet Archive carries a public-domain licence in its metadata; the film was produced for the U.S. Federal Civil Defense Administration, a United States government work.',
    source: 'https://archive.org/details/DuckandC1951', sourceName: 'Internet Archive',
    checked: '2026-12-01',
  },
];

function createHandlers(ctx) {
  const { json } = ctx;
  return {
    /* The whole shelf, as data. The works keep their titles, authors,
       and license lines — content keeps its speech; only the room's
       own furniture is wordless. */
    shelf(res) {
      return json(res, 200, { ok: true, shelf: SHELF });
    },
  };
}

module.exports = { createHandlers, SHELF };

// The photos of Lake Malawi that come with ThabiPhone. Everybody may use them
// as long as the photographer and the licence stay with them. The large ones are
// in `src-tauri/photos`, under the same names.
const files = import.meta.glob("../images/photos/*.webp", { eager: true, import: "default", query: "?url" });

const BY = { name: "CC BY 2.0", address: "https://creativecommons.org/licenses/by/2.0" };
const SHARED = { name: "CC BY-SA 2.0", address: "https://creativecommons.org/licenses/by-sa/2.0" };
const SHARED_4 = { name: "CC BY-SA 4.0", address: "https://creativecommons.org/licenses/by-sa/4.0" };

const photo = (id, name, author, licence, page) => ({
  id,
  name,
  author,
  licence,
  source: `https://commons.wikimedia.org/wiki/File:${page}`,
  small: files[`../images/photos/${id}.webp`],
});

export const PHOTOS = [
  photo("rocky-shore", "Rocky shore", "Joachim Huber", SHARED, "Cape_McLear,_Malawi_(2499273862).jpg"),
  photo("island", "Blue bay", "Joachim Huber", SHARED, "Cape_McLear,_Malawi_(2498435659).jpg"),
  photo("sunbeams", "Sun through clouds", "Ludger Heide", SHARED, "Dawn_on_the_lakeshore_(15060934602).jpg"),
  photo("golden-lake", "Golden lake", "Ludger Heide", SHARED, "Dugout_on_Lake_Malawi_(14874751077).jpg"),
  photo("nkhata-bay", "Nkhata Bay", "Geoff Gallice", BY, "Flickr_-_ggallice_-_Lake_Malawi_sunset_(1).jpg"),
  photo("cape-sunset", "Cape McLear sunset", "Joachim Huber", SHARED, "Sunset_at_Cape_McLear,_Malawi_(2498458083).jpg"),
  photo("dugouts", "Dugout canoes", "Collinsalex2", SHARED_4, "Dugout_canoes.jpg"),
  photo("evening-rocks", "Evening rocks", "Joachim Huber", SHARED, "Lake_Malawi_(2490513524).jpg"),
];

// Populates the gallery from the optional generated data manifest.
// site/data/gallery.json is produced by CI and is git-ignored.
fetch("data/gallery.json")
    .then(function (r) { return r.ok ? r.json() : []; })
    .then(function (items) {
        var gallery = document.getElementById("gallery");
        var status = document.getElementById("status");
        if (!items.length) { return; }
        status.textContent = items.length + " verified captures";
        items.forEach(function (item) {
            var fig = document.createElement("figure");
            var img = document.createElement("img");
            img.src = item.image;
            img.alt = item.title;
            var cap = document.createElement("figcaption");
            cap.textContent = item.title;
            fig.appendChild(img);
            fig.appendChild(cap);
            gallery.appendChild(fig);
        });
    })
    .catch(function () { /* no generated gallery yet */ });
